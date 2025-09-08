use napi::bindgen_prelude::*;
use napi_derive::napi;
use pdfium_render::prelude::*;
use std::sync::Arc;
extern crate num_cpus;

pub mod document;
pub mod worker_pool;
pub mod worker_protocol;
use worker_protocol::*;

use document::print_page;

use worker_pool::WorkerPoolHandle;

// NAPI async tasks
pub struct PrintTask {
  pub input: Buffer,
  pub page_number: Option<u16>,
  pub zoom: Option<f64>,
  pub password: Option<String>,
  pub worker_pool: Arc<WorkerPoolHandle>,
}

impl Task for PrintTask {
  type Output = Buffer;
  type JsValue = Buffer;

  fn compute(&mut self) -> Result<Self::Output> {
      let request = WorkRequest {
          operation: Operation::Print {
              page_number: self.page_number.unwrap_or(0),
              zoom: self.zoom.unwrap_or(1.0) as f32,
          },
          input_data: self.input.to_vec(),
          password: self.password.clone(),
      };

      let response = self.worker_pool.process_request(request).map_err(|e| Error::from_reason(e.to_string()))?;

      match response.result {
          WorkResult::Success { output_data } => Ok(output_data.into()),
          WorkResult::Error { message } => Err(Error::from_reason(message)),
      }
  }

  fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
      Ok(output)
  }
}


#[napi(object)]
#[derive(Clone)]
pub struct DocumentProcessorConfig {
  /// Number of worker processes to spawn. If None, uses number of CPU cores.
  /// Example: Some(4) to use 4 workers
  pub num_workers: Option<u32>,
  /// Custom path to the PDF worker binary. If None, uses default search paths.
  /// Example: Some("/path/to/pdf-worker") to use a custom worker binary
  pub worker_binary_path: Option<String>,
}

impl Default for DocumentProcessorConfig {
  fn default() -> Self {
    Self {
      num_workers: None,
      worker_binary_path: None,
    }
  }
}

pub fn print(
  input_data: &[u8],
  page_number: Option<u16>,
  zoom: Option<f64>,
  password: Option<String>,
) -> std::result::Result<Vec<u8>, String> {
  let page_number = page_number.unwrap_or(0);
  let zoom = zoom.unwrap_or(1.0) as f32;
  // Initialize Pdfium
  let bindings = match Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path("./"))
    .or_else(|_| Pdfium::bind_to_system_library())
  {
    Ok(bindings) => bindings,
    Err(err) => return Err(format!("Failed to initialize PDFium: {}", err)),
  };

  let pdfium = Pdfium::new(bindings);

  // Load the PDF document from the input buffer
  let document = match pdfium.load_pdf_from_byte_slice(input_data, password.as_deref()) {
    Ok(document) => document,
    Err(err) => match err {
      PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
        return Err("Password protected".to_string())
      }
      _ => return Err(format!("Failed to load PDF document: {}", err)),
    },
  };

  let buffer = match print_page(&document, page_number, zoom) {
    Ok(buffer) => buffer,
    Err(err) => return Err(err),
  };

  Ok(buffer.into())
}

#[napi]
pub struct DocumentProcessor {
  worker_pool: Arc<worker_pool::WorkerPoolHandle>,
}

#[napi]
impl DocumentProcessor {
  #[napi(constructor)]
  pub fn new(config: DocumentProcessorConfig) -> napi::Result<Self> {
    let num_workers = config
      .num_workers
      .map(|n| n as usize)
      .or_else(|| {
        std::env::var("PDF_WORKERS")
          .ok()
          .and_then(|s| s.parse().ok())
      })
      .unwrap_or_else(num_cpus::get);

    let worker_pool = Arc::new(worker_pool::WorkerPoolHandle::new(
      num_workers,
    ).unwrap());

    Ok(DocumentProcessor { worker_pool })
  }

  #[napi(ts_return_type = "Promise<Buffer>")]
  pub fn print(
    &self,
    input: Buffer,
    page_number: Option<u16>,
    zoom: Option<f64>,
    password: Option<String>,
  ) -> AsyncTask<PrintTask> {
    AsyncTask::new(PrintTask {
      input,
      page_number,
      zoom,
      password,
      worker_pool: Arc::clone(&self.worker_pool),
    })
  }
}
