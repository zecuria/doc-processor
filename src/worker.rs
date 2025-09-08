use pdfium_render::prelude::*;
use std::io::Write;
use core::time::Duration;

mod document;
use document::{print_page};
mod worker_protocol;
use worker_protocol::*;
use iceoryx2::prelude::*;
use iceoryx2::port::server::Server;

const CYCLE_TIME: Duration = Duration::from_millis(10);

fn print_message(message: &str) {
    eprintln!("Worker: {}", message);
    std::io::stderr().flush().unwrap();
}

struct Worker {
    pdfium: Pdfium,
    server: Server<ipc::Service, [u8], (), [u8], ()>,
    node: Node<ipc::Service>,
}

impl Worker {
    fn new(id: String) -> Result<Self, String> {
        let bindings = Pdfium::bind_to_library(
            Pdfium::pdfium_platform_library_name_at_path("./")
        )
        .or_else(|_| Pdfium::bind_to_system_library())
        .map_err(|e| format!("Failed to bind PDFium: {}", e))?;

        let node = NodeBuilder::new().create::<ipc::Service>().unwrap();

        print_message("Worker setup node");

        // set the service name to the current pid
        let service_name = ServiceName::new(&id)
            .map_err(|e| format!("Failed to create service name: {}", e))?;
        let service = node.service_builder(&service_name).request_response::<[u8], [u8]>().open_or_create().unwrap();
        print_message(&format!("Worker setup service name: {}", service_name));

        let server = service.server_builder().initial_max_slice_len(1_000_000).allocation_strategy(AllocationStrategy::BestFit).create().unwrap();

        print_message("Worker setup server");

        Ok(Worker {
            pdfium: Pdfium::new(bindings),
            server: server,
            node: node,
        })
    }

    fn run(&self) {
        while self.node.wait(CYCLE_TIME).is_ok() {
            while let Some(active_request) = self.server.receive().unwrap() {
                let request_buf = active_request.payload();
                let request = rkyv::from_bytes::<WorkRequest, rkyv::rancor::Error>(&request_buf)
                    .map_err(|e| format!("Failed to deserialize request: {:?}", e)).unwrap();
                let response = self.process_request_safe(request);
                let response_buf = rkyv::to_bytes::<rkyv::rancor::Error>(&response)
                    .map_err(|e| format!("Failed to serialize response: {:?}", e)).unwrap();
                let response = active_request.loan_slice_uninit(response_buf.len()).unwrap();
                let response = response.write_from_slice(&response_buf);
                response.send().unwrap();
            }
        }
    }

    fn process_request(&self, request: WorkRequest) -> WorkResponse {
        let result = match request.operation {
            Operation::Print { page_number, zoom } => {
                self.process_print(&request.input_data, page_number, zoom, request.password)
            }
        };

        WorkResponse { result }
    }

    fn process_request_safe(&self, request: WorkRequest) -> WorkResponse {
        // Wrap the processing in a panic handler
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.process_request(request)
        })) {
            Ok(response) => response,
            Err(panic) => {
                let msg = if let Some(s) = panic.downcast_ref::<&str>() {
                    format!("Worker panicked: {}", s)
                } else if let Some(s) = panic.downcast_ref::<String>() {
                    format!("Worker panicked: {}", s)
                } else {
                    "Worker panicked with unknown error".to_string()
                };

                print_message(&msg);

                WorkResponse {
                    result: WorkResult::Error { message: msg },
                }
            }
        }
    }

    fn process_print(
        &self,
        input_data: &[u8],
        page_number: u16,
        zoom: f32,
        password: Option<String>,
    ) -> WorkResult {
        // Load PDF document
        let document = match self.pdfium.load_pdf_from_byte_slice(input_data, password.as_deref()) {
            Ok(doc) => doc,
            Err(PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError)) => {
                return WorkResult::Error { message: "Password protected".to_string() };
            }
            Err(e) => {
                return WorkResult::Error { message: format!("Failed to load PDF: {}", e) };
            }
        };

        // Print the page
        let output = match print_page(&document, page_number, zoom) {
            Ok(data) => data,
            Err(e) => return WorkResult::Error { message: e },
        };

        WorkResult::Success {
            output_data: output,
        }
    }
}

fn main() {
    // Check if this is actually a worker process
    print_message(&format!("Worker process started (PID: {})", std::process::id()));
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] != "--worker" {
        eprintln!("This binary should be run as a worker process with --worker flag");
        std::process::exit(1);
    }
    let id: String = args.get(2).unwrap_or(&"0".to_string()).parse().unwrap();
    print_message("Worker process args check passed");

    let worker = match Worker::new(id) {
        Ok(w) => w,
        Err(e) => {
            print_message(&format!("[Worker] Failed to initialize: {}", e));
            std::process::exit(1);
        }
    };

    print_message(&format!("Worker process initialized (PID: {})", std::process::id()));

    worker.run();
}
