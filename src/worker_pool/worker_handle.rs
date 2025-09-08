use crossbeam_channel::{unbounded, Receiver, Sender};
use iceoryx2::port::client::Client;
use std::process::{Child, Command, Stdio};
use std::io::{BufRead, BufReader};
use std::thread::{self, JoinHandle};
use std::path::PathBuf;
use iceoryx2::prelude::*;
use iceoryx2_bb_posix::adaptive_wait::AdaptiveWaitBuilder;

use uuid::Uuid;

use crate::worker_protocol::*;

pub struct WorkerHandle {
  pub process: Child,
  pub request_sender: Sender<(WorkRequest, Sender<Result<WorkResponse,String>>)>,
  pub thread: Option<JoinHandle<()>>,
}

impl WorkerHandle {
  pub fn new(worker_path: PathBuf, id: usize, available_sender: Sender<usize>) -> Result<Self, String> {
    println!("Spawning worker process: {}", worker_path.display());

    let internal_id: String = Uuid::new_v4().to_string();
    let mut cmd = Command::new(&worker_path);
    cmd.arg("--worker")
        .arg(internal_id.clone())
        .stdin(Stdio::inherit())   // Pipe stdin to main process's stdin
        .stderr(Stdio::piped())    // Capture stderr for real-time processing
        .stdout(Stdio::piped());   // Capture stdout for real-time processing

    let mut process = cmd.spawn()
      .map_err(|e| format!("Failed to spawn worker {}: {}", id, e))?;

    // Set up real-time output capture and forwarding
    if let Some(stdout) = process.stdout.take() {
      let worker_id_stdout = id;
      thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
          if let Ok(line) = line {
            println!("[Worker {}] {}", worker_id_stdout, line);
          }
        }
      });
    }

    if let Some(stderr) = process.stderr.take() {
      let worker_id_stderr = id;
      thread::spawn(move || {
        let reader = BufReader::new(stderr);
        for line in reader.lines() {
          if let Ok(line) = line {
            eprintln!("[Worker {}] {}", worker_id_stderr, line);
          }
        }
      });
    }

    // Create a channel for this worker
    let (worker_sender, worker_receiver): (
      Sender<(WorkRequest, Sender<Result<WorkResponse,String>>)>,
      Receiver<(WorkRequest, Sender<Result<WorkResponse,String>>)>
    ) = unbounded();


    let worker_id = id;

    let thread = thread::spawn(move || {
      let client = Self::create_client(&internal_id).unwrap();
      // Process requests for this worker
      while let Ok((request, response_sender)) = worker_receiver.recv() {
        // Send request to worker process
        let result = Self::request(&client, &request);

        // Send response back to caller
        let _ = response_sender.send(result);

        // Mark this worker as available again
        let _ = available_sender.send(worker_id);
      }
    });

    Ok(WorkerHandle { process, request_sender: worker_sender, thread: Some(thread) })
  }

  fn create_client(worker_id: &String) -> Result<Client<ipc::Service, [u8], (), [u8], ()>, String> {
    let node = NodeBuilder::new()
      .create::<ipc::Service>()
      .map_err(|e| format!("Failed to create node: {}", e))?;

    let service_name = ServiceName::new(worker_id).unwrap();

    let service = node
      .service_builder(&service_name)
      .request_response::<[u8], [u8]>()
      .open_or_create()
      .map_err(|e| format!("Failed to create service: {}", e))?;

    let client = service
      .client_builder()
      .initial_max_slice_len(1_000_000)
      .allocation_strategy(AllocationStrategy::PowerOfTwo)
      .create()
      .map_err(|e| format!("Failed to create client: {}", e))?;

    Ok(client)
  }

  fn request(client: &Client<ipc::Service, [u8], (), [u8], ()>, request: &WorkRequest) -> Result<WorkResponse, String> {
		let request_bytes = rkyv::to_bytes::<rkyv::rancor::Error>(request)
			.map_err(|e| format!("Failed to serialize request: {:?}", e))?;

		let request = client.loan_slice_uninit(request_bytes.len()).unwrap();
		let request = request.write_from_slice(&request_bytes);
		let pending_response = request.send().unwrap();
		println!("Pool : waiting for response");
		let mut final_response: Result<WorkResponse, String> = Err("No response received".to_string());
		// works when commenting out
		// std::thread::sleep(std::time::Duration::from_secs(1));
		let mut adaptive_wait = AdaptiveWaitBuilder::new().create().unwrap();

		loop {
			while let Some(response) = pending_response.receive().map_err(|e| { println!("Pool : failed to receive response: {:?}", e); format!("Failed to receive response: {:?}", e)})? {
				let response_buf = response.payload();
				let response = rkyv::from_bytes::<WorkResponse, rkyv::rancor::Error>(&response_buf)
					.map_err(|e| format!("Failed to deserialize response: {:?}", e))?;
				println!("Pool : received response");
				final_response = Ok(response);
			}
			if final_response.is_ok() {
				break;
			}
			adaptive_wait.wait().unwrap();
		}

		final_response
	}
}
