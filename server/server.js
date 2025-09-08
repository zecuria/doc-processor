const express = require('express');
const cors = require('cors');
const { DocumentProcessor } = require('../index.js');
const axios = require('axios');

const app = express();
const port = process.env.PORT || 8080;

// Enable CORS for all routes


const processor = new DocumentProcessor({
  numWorkers: 2,
});

app.use(cors());

const sourcePromiseCache = new Map();

async function getOrFetchSource(source) {
  if (sourcePromiseCache.has(source)) {
    return sourcePromiseCache.get(source);
  }
  const response = await axios.get(source, { responseType: 'arraybuffer' });
  sourcePromiseCache.set(source, response);
  return response;
}

// Helper function to fetch document from URL
async function fetchDocument(source) {
  try {
    const response = await getOrFetchSource(source);
    return Buffer.from(response.data);
  } catch (error) {
    throw new Error(`Failed to fetch document from ${source}: ${error.message}`);
  }
}

// Endpoint to get a PDF page as an image
app.get('/document/page', async (req, res) => {
  try {
    const { source, page, zoom } = req.query;

    // Validate required parameters
    if (!source) {
      return res.status(400).json({ error: 'source parameter is required' });
    }
    if (!page) {
      return res.status(400).json({ error: 'page parameter is required' });
    }
    if (!zoom) {
      return res.status(400).json({ error: 'zoom parameter is required' });
    }

    // Validate parameter types and values
    const pageNumber = parseInt(page, 10);
    const zoomLevel = parseFloat(zoom, 10);

    if (isNaN(pageNumber) || pageNumber < 0) {
      return res.status(400).json({ error: 'page must be a non-negative integer' });
    }
    if (isNaN(zoomLevel) || zoomLevel <= 0) {
      return res.status(400).json({ error: 'zoom must be greater than zero' });
    }

    // Fetch document
    const documentBuffer = await fetchDocument(source);

    // Generate page image
    const imageBuffer = await processor.print(documentBuffer, pageNumber, zoomLevel);

    // Set response headers for WebP image
    res.set({
      'Content-Type': 'image/webp',
      'Content-Length': imageBuffer.length,
    });

    res.send(imageBuffer);
  } catch (error) {
    console.error('Error processing document page:', error);
    res.status(500).json({ error: 'Internal server error', message: error.message });
  }
});

// Health check endpoint
app.get('/healthcheck', (req, res) => {
  res.json({ status: 'OK', timestamp: new Date().toISOString() });
});

// Error handling middleware
app.use((err, req, res, next) => {
  console.error('Unhandled error:', err);
  res.status(500).json({ error: 'Internal server error' });
});

// Start server
app.listen(port, () => {
  console.log(`Document processor server running on port ${port}`);
  console.log(`Available endpoints:`);
  console.log(`  GET /document/page?source=<url>&page=<number>&zoom=<number>`);
  console.log(`  GET /healthcheck`);
});

module.exports = app;
