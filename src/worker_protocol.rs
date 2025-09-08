use rkyv::{Archive, Deserialize, Serialize};

#[derive(Archive, Deserialize, Serialize, Debug, Clone)]
pub struct WorkRequest {
  pub operation: Operation,
  pub input_data: Vec<u8>,
  pub password: Option<String>,
}

#[derive(Archive, Deserialize, Serialize, Debug, Clone)]
pub enum Operation {
  Print {
    page_number: u16,
    zoom: f32,
  },
}

#[derive(Archive, Deserialize, Serialize, Debug)]
pub struct WorkResponse {
  pub result: WorkResult,
}

#[derive(Archive, Deserialize, Serialize, Debug)]
pub enum WorkResult {
  Success { output_data: Vec<u8> },
  Error { message: String },
}
