use pdfium_render::prelude::*;

pub fn print_page(document: &PdfDocument, page_number: u16, zoom: f32) -> Result<Vec<u8>, String> {
  // Get the page
  let mut page = match document.pages().get(page_number) {
    Ok(page) => page,
    Err(err) => return Err(format!("Failed to get page {}: {}", page_number, err)),
  };

  // Flatten the page
  if let Err(err) = page.flatten() {
    return Err(format!("Failed to flatten page: {}", err));
  }

  // Get the page again after flattening
  let page = match document.pages().get(page_number) {
    Ok(page) => page,
    Err(err) => return Err(format!("Failed to get page after flattening: {}", err)),
  };

  // Create render config
  let render_config = PdfRenderConfig::new()
    .scale_page_by_factor(zoom)
    .render_annotations(true);

  // Render the page to a bitmap
  let bitmap = match page.render_with_config(&render_config) {
    Ok(bitmap) => bitmap,
    Err(err) => return Err(format!("Failed to render page: {}", err)),
  };

  // Convert to image
  let image = bitmap.as_image();

  // Encode to WebP format
  let mut buffer = Vec::new();
  let mut cursor = std::io::Cursor::new(&mut buffer);
  match image.write_to(&mut cursor, image::ImageFormat::WebP) {
    Ok(_) => (),
    Err(err) => return Err(format!("Failed to encode image: {}", err)),
  };

  Ok(buffer)
}
