// Parse a synthetic two-page PDF with the same bundled modules as the webview.
// No canvas or system browser is involved in this host test.
import assert from "node:assert/strict";
import {webcrypto} from "node:crypto";
const objects=[
 "<< /Type /Catalog /Pages 2 0 R >>",
 "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
 "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Resources << >> >>",
 "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 800 600] /Resources << >> >>"
];
let data="%PDF-1.4\n",xref="xref\n0 5\n0000000000 65535 f \n";
objects.forEach((value,i)=>{
 xref+=String(data.length).padStart(10,"0")+" 00000 n \n";
 data+=(i+1)+" 0 obj\n"+value+"\nendobj\n";
});
data+=xref+"trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n"+data.length+"\n%%EOF\n";
globalThis.crypto??=webcrypto;
globalThis.navigator??={platform:"Linux",userAgent:"test"};
globalThis.DOMMatrix??=class {};
Uint8Array.prototype.toHex??=function(){return Buffer.from(this).toString("hex")};
Promise.try??=(fn,...args)=>new Promise(resolve=>resolve(fn(...args)));
Promise.withResolvers??=()=>{let resolve,reject;const promise=new Promise((yes,no)=>{resolve=yes;reject=no});return {promise,resolve,reject}};
const runtime=globalThis.process;
try{
 globalThis.process=undefined;
 const pdf=await import("../apps/desktop/dist/pdfjs/pdf.js");
 globalThis.pdfjsWorker=await import("../apps/desktop/dist/pdfjs/pdf.worker.js");
 const task=pdf.getDocument({data:new TextEncoder().encode(data),useWasm:false,disableFontFace:true});
 try {
  const book=await task.promise;
  assert.equal(book.numPages,2);
  assert.equal((await book.getPage(1)).getViewport({scale:2}).width,600);
  assert.equal((await book.getPage(2)).getViewport({scale:1}).height,600);
  console.log("PDF.js",pdf.version,"two pages OK");
 } finally {await task.destroy()}
}finally{globalThis.process=runtime}
