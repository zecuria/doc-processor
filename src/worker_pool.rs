use crossbeam_channel::{bounded, unbounded, Receiver, Sender};
use std::thread;
use std::path::PathBuf;
use crate::worker_protocol::*;

mod embed_worker;
use embed_worker::*;

mod worker_handle;
use worker_handle::*;

// Handle to communicate with the worker pool thread
pub struct WorkerPoolHandle {
	request_sender: Sender<(WorkRequest, Sender<Result<WorkResponse, String>>)>,
}

impl WorkerPoolHandle {
	pub fn new(num_workers: usize) -> Result<Self, String> {
		// Ensure the worker binary is extracted
		let worker_path = WORKER_BINARY_PATH.as_ref()
			.map_err(|e| format!("Failed to extract worker binary: {}", e))?
			.clone();

		let (request_sender, request_receiver) = unbounded();

		// Spawn the worker pool in a separate thread
		thread::spawn(move || {
			let mut pool = match WorkerPool::new(num_workers, request_receiver, worker_path) {
				Ok(pool) => pool,
				Err(e) => {
					eprintln!("Failed to create worker pool: {}", e);
					return;
				}
			};
			pool.run();
		});

		Ok(WorkerPoolHandle { request_sender })
	}

	pub fn process_request(&self, request: WorkRequest) -> Result<WorkResponse, String> {
		let (response_sender, response_receiver) = bounded(1);

		self.request_sender
			.send((request, response_sender))
			.map_err(|_| "Worker pool shut down".to_string())?;

		let result = response_receiver
			.recv()
			.map_err(|_| "Worker pool failed to respond".to_string())?;

		result
	}
}

impl Drop for WorkerPoolHandle {
	fn drop(&mut self) {
		cleanup_worker_binary();
	}
}

struct WorkerPool {
	workers: Vec<WorkerHandle>,
	request_receiver: Receiver<(WorkRequest, Sender<Result<WorkResponse, String>>)>,
	available_receiver: Receiver<usize>,
}

impl WorkerPool {
	fn new(
		num_workers: usize,
		request_receiver: Receiver<(WorkRequest, Sender<Result<WorkResponse, String>>)>,
		worker_path: PathBuf,
	) -> std::result::Result<Self, String> {
		let (available_workers, available_receiver) = bounded(num_workers);
		let mut workers = Vec::with_capacity(num_workers);

    // Spawn worker processes using the extracted binary
		for i in 0..num_workers {
			let worker_id = i;

      let worker = WorkerHandle::new(worker_path.clone(), worker_id, available_workers.clone())
				.map_err(|e| format!("Failed to create worker {}: {}", worker_id, e))?;

			workers.push(worker);

			// Mark worker as initially available
			available_workers.send(i)
				.map_err(|_| "Failed to mark worker as available".to_string())?;
		}

		Ok(WorkerPool {
			workers,
			request_receiver,
			available_receiver,
		})
	}


	fn run(&mut self) {
		// Process incoming requests
		while let Ok((request, response_sender)) = self.request_receiver.recv() {
			// Wait for an available worker
			if let Ok(worker_id) = self.available_receiver.recv() {
				// Send request to the worker's thread
				let worker = &self.workers[worker_id];
				if let Err(_) = worker.request_sender.send((request, response_sender)) {
					// Worker thread is dead - could log error here if needed
				}
			}
		}
	}

}

impl Drop for WorkerPool {
	fn drop(&mut self) {
		// Take ownership of workers to properly clean them up
		let workers = std::mem::take(&mut self.workers);
		for mut worker in workers {
			let _ = worker.process.kill();
			if let Some(thread) = worker.thread.take() {
				let _ = thread.join();
			}
		}
	}
}
