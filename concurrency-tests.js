/**
 * Simple PDF Page Endpoint Warming Test
 *
 * Features:
 * - Page endpoint warming test only (which calls the print function internally)
 * - Multiple PDF sizes (small, medium, large)
 * - Baseline response time establishment
 *
 * Configuration:
 * 1. Add/modify PDFs in PDF_SOURCES object
 * 2. Set number of warming iterations
 */

const http = require('http');
const { performance } = require('perf_hooks');

// Configuration
const BASE_URL = 'http://localhost:8080';
const REQUEST_TIMEOUT = 30000; // 30 seconds
const WARMING_ITERATIONS = 5; // Number of iterations per PDF in warming stage

// PDF test files categorized by size
// Note: Replace these with your own PDFs or local file URLs if needed
// For authenticated PDFs, you may need to modify the request headers in makeRequest()
const PDF_SOURCES = {
  small: [
    {
      url: 'https://www.w3.org/WAI/ER/tests/xhtml/testfiles/resources/pdf/dummy.pdf',
      name: 'W3C Dummy PDF',
      approxSize: '13KB',
      pageCount: 1
    },
    {
      url: 'https://hexapdf.gettalong.org/examples/standard_pdf_fonts.pdf',
      name: 'HexaPDF Standard Fonts',
      approxSize: '17KB',
      pageCount: 2
    },
    {
      url: 'https://ontheline.trincoll.edu/images/bookdown/sample-local-pdf.pdf',
      name: 'Sample PDF Object',
      approxSize: '50KB',
      pageCount: 3
    },
		{
      url: 'https://pdfobject.com/pdf/sample.pdf',
      name: 'Sample PDF Object 2',
      approxSize: '18KB',
      pageCount: 1
		}
  ],
  medium: [
    {
      url: 'http://www.pdf995.com/samples/pdf.pdf',
      name: 'PDF995 Sample',
      approxSize: '433KB',
      pageCount: 5
    },
    {
			url: 'https://adamharley.com/misc/HARLEYthesis2012.pdf',
			name: 'COGNITIVE SWITCHING',
			approxSize: '1MB',
			pageCount: 46
		},
		{
			url: 'https://arxiv.org/pdf/2507.15209',
			name: 'Multipole Algorithm',
			approxSize: '748 KB',
			pageCount: 15
		},
		{
			url: 'https://arxiv.org/pdf/2507.15242',
			name: 'Multipole Algorithm',
			approxSize: '763KB',
			pageCount: 10
		}
  ],
  large: [
		{
			url: 'https://www.princexml.com/samples/catalogue/PrinceCatalogue.pdf',
			name: 'Prince Catalogue',
			approxSize: '7MB',
			pageCount: 4
		},
		{
			url: 'https://www.princexml.com/samples/icelandic/dictionary.pdf',
			name: 'Icelandic Dicationary',
			approxSize: '4.5MB',
			pageCount: 660
		},
    {
      url: 'https://arxiv.org/pdf/2501.08363',
      name: 'Enhance Cell Representations',
      approxSize: '42.8MB',
      pageCount: 116
    },
    {
      url: 'https://www.nasa.gov/wp-content/uploads/2018/09/nasa_systems_engineering_handbook_0.pdf',
      name: 'NASA Systems Engineering Handbook',
      approxSize: '3.6MB',
      pageCount: 297
    },
		{
			url: 'https://arxiv.org/pdf/2412.04457',
			name: 'Monocular Dynamic Gaussian Splatting',
			approxSize: '19MB',
			pageCount: 42
		},
		{
      url: 'http://research.nhm.org/pdfs/10840/10840-001.pdf',
      name: 'NHM Research Paper',
      approxSize: '11.3MB',
      pageCount: 52
    }
  ]
};

// Endpoint configuration
const ENDPOINT = {
  name: 'Page API (Print Function)',
  color: '🖨️',
  buildUrl: (pdf) => {
    // Use page 0 and zoom 1.0 as defaults for the "print" test
    return `${BASE_URL}/document/page?source=${encodeURIComponent(pdf.url)}&page=0&zoom=1.0`;
  }
};




// Helper function to make HTTP request to print endpoint
function makeRequest(pdf) {
  return new Promise((resolve) => {
    const startTime = performance.now();
    const url = ENDPOINT.buildUrl(pdf);

    const req = http.get(url, (res) => {
      let data = '';

      res.on('data', (chunk) => {
        data += chunk;
      });

      res.on('end', () => {
        const endTime = performance.now();
        const duration = (endTime - startTime) / 1000;

        resolve({
          startTime,
          endTime,
          duration,
          statusCode: res.statusCode,
          dataLength: data.length,
          error: res.statusCode !== 200 ? `HTTP ${res.statusCode}` : null,
          pdfName: pdf.name,
          pdfUrl: pdf.url
        });
      });
    });

    req.on('error', (err) => {
      const endTime = performance.now();
      const duration = (endTime - startTime) / 1000;

      resolve({
        startTime,
        endTime,
        duration,
        error: err.message,
        pdfName: pdf.name,
        pdfUrl: pdf.url
      });
    });

    // Set timeout
    req.setTimeout(REQUEST_TIMEOUT, () => {
      req.destroy();
      const endTime = performance.now();
      const duration = (endTime - startTime) / 1000;

      resolve({
        startTime,
        endTime,
        duration,
        error: `Request timeout (${REQUEST_TIMEOUT/1000}s)`,
        pdfName: pdf.name,
        pdfUrl: pdf.url
      });
    });
  });
}


// Warming stage to establish baseline response times for page endpoint
async function runWarmingStage() {
  console.log('\n🔥 Starting Page Endpoint Warming Stage');
  console.log('═'.repeat(80));
  console.log('Testing each PDF with the Page API (which calls print internally) to establish baseline response times.\n');

  const warmingResults = {
    bySize: {
      small: { print: [] },
      medium: { print: [] },
      large: { print: [] }
    },
    byPdf: new Map()
  };

  let totalWarmingRequests = 0;
  let totalSuccessful = 0;

  // Test each PDF size category
  for (const [size, pdfs] of Object.entries(PDF_SOURCES)) {
    const sizeIcon = { small: '📄', medium: '📑', large: '📚' }[size];
    console.log(`\n${sizeIcon} Testing ${size.toUpperCase()} PDFs:`);

    for (const pdf of pdfs) {
      console.log(`\n  📋 ${pdf.name} (${pdf.approxSize}):`);
      const pdfResults = { print: [] };

      // Test page endpoint (which calls print internally)
      console.log(`    🖨️ Page API tests:`);
      for (let i = 1; i <= WARMING_ITERATIONS; i++) {
        totalWarmingRequests++;
        try {
          const result = await makeRequest(pdf);

          if (result.error) {
            console.log(`      Iteration ${i}: ${result.error} ❌`);
          } else {
            console.log(`      Iteration ${i}: ${result.duration.toFixed(3)}s ✅`);
            pdfResults.print.push(result.duration);
            warmingResults.bySize[size].print.push(result.duration);
            totalSuccessful++;
          }
        } catch (err) {
          console.log(`      Iteration ${i}: ${err.message} ❌`);
        }
      }

      // Store results for this PDF
      warmingResults.byPdf.set(pdf.name, pdfResults);

      // Show summary for this PDF
      if (pdfResults.print.length > 0) {
        const avgPrint = pdfResults.print.reduce((a, b) => a + b, 0) / pdfResults.print.length;
        console.log(`    📊 Summary for ${pdf.name}:`);
        console.log(`      Page API: avg=${avgPrint.toFixed(3)}s, min=${Math.min(...pdfResults.print).toFixed(3)}s, max=${Math.max(...pdfResults.print).toFixed(3)}s`);
      }
    }
  }

  // Display warming stage summary
  console.log('\n' + '═'.repeat(80));
  console.log('🔥 Page Endpoint Warming Summary - Baseline Response Times');
  console.log('═'.repeat(80));
  console.log(`Total warming requests: ${totalWarmingRequests}`);
  console.log(`Successful requests: ${totalSuccessful} (${((totalSuccessful / totalWarmingRequests) * 100).toFixed(1)}%)\n`);

  // Summary by PDF size
  console.log('📏 Average Response Times by PDF Size:');
  console.log('Size   | Page API (avg/min/max)');
  console.log('-'.repeat(40));

  ['small', 'medium', 'large'].forEach(size => {
    const icon = { small: '📄', medium: '📑', large: '📚' }[size];
    const printTimes = warmingResults.bySize[size].print;

    let printStats = 'No data';
    if (printTimes.length > 0) {
      const avg = printTimes.reduce((a, b) => a + b, 0) / printTimes.length;
      const min = Math.min(...printTimes);
      const max = Math.max(...printTimes);
      printStats = `${avg.toFixed(2)}s / ${min.toFixed(2)}s / ${max.toFixed(2)}s`;
    }

    console.log(`${icon} ${size.padEnd(6)} | ${printStats}`);
  });

  // Find slowest PDF
  console.log('\n⚠️  Slowest PDF (baseline):');
  let slowestPrint = { name: '', time: 0 };

  warmingResults.byPdf.forEach((results, pdfName) => {
    if (results.print.length > 0) {
      const maxPrint = Math.max(...results.print);
      if (maxPrint > slowestPrint.time) {
        slowestPrint = { name: pdfName, time: maxPrint };
      }
    }
  });

  if (slowestPrint.name) {
    console.log(`   Page API: ${slowestPrint.name} (${slowestPrint.time.toFixed(3)}s)`);
  }

  console.log('\n✅ Page endpoint warming stage completed!\n');

  return warmingResults;
}

// Main function
async function main() {
  console.log('🖨️ Simple PDF Page Endpoint Warming Test');
  console.log(`Time: ${new Date().toISOString()}`);

  console.log(`\n📚 Available PDF Sources:`);
  Object.entries(PDF_SOURCES).forEach(([size, pdfs]) => {
    const icon = { small: '📄', medium: '📑', large: '📚' }[size];
    console.log(`\n${icon} ${size.toUpperCase()} PDFs:`);
    pdfs.forEach(pdf => {
      console.log(`   - ${pdf.name} (${pdf.approxSize}, ${pdf.pageCount} pages)`);
    });
  });

  console.log(`\n🔌 Endpoint configured:`);
  console.log(`  ${ENDPOINT.color} ${ENDPOINT.name}`);

  // Run warming stage only
  console.log('\n🚀 Starting page endpoint warming test...');
  const warmingResults = await runWarmingStage();

  console.log('✅ Page endpoint warming test completed!');
}

// Run the test
main().catch(console.error);
