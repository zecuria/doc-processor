# Minimum reproduction for Instability

Run the following:
- `docker build -t doc-processor .`
- `docker run -p 8080:8080 doc-processor`


Then in a different terminal run:
`node ./concurrency-tests.js`


Outcome:
In the large PDFs the following is observed:
```
📚 Testing LARGE PDFs:

  📋 Icelandic Dicationary (4.5MB):
    🖨️ Page API tests:
      Iteration 1: 4.551s ✅
      Iteration 2: 0.079s ✅
      Iteration 3: 0.064s ✅
      Iteration 4: 0.067s ✅
      Iteration 5: 0.071s ✅
    📊 Summary for Icelandic Dicationary:
      Page API: avg=0.966s, min=0.064s, max=4.551s

  📋 Enhance Cell Representations (42.8MB):
    🖨️ Page API tests:
      Iteration 1: 18.019s ✅
      Iteration 2: socket hang up ❌
      Iteration 3: read ECONNRESET ❌
      Iteration 4: read ECONNRESET ❌
      Iteration 5: read ECONNRESET ❌
    📊 Summary for Enhance Cell Representations:
      Page API: avg=18.019s, min=18.019s, max=18.019s
```

This only happens when the number of workers is over 1. In production this is also accompanied with `Bus Error`
