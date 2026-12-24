import {matches} from "../apps/desktop/dist/search.js";
import assert from "node:assert/strict";
const files=["a/Ä.txt","a/d/ä.txt","aa/ä.txt","a/b","ä.txt"];
const hits=(query,scope)=>files.filter(p=>matches(p,"a",query,scope));
assert.deepEqual(hits("","everywhere"),["a/Ä.txt","a/b"]);
assert.deepEqual(hits("ä","nested"),files.slice(0,2));
assert.deepEqual(hits("Ä","here"),[files[0]]);
assert.equal(hits("Ä","everywhere").length,4);

import {documentKind,lineEndings} from "../apps/desktop/dist/documents.js";
assert.equal(documentKind("test/Å.PDF"),"readPDF");
assert.equal(documentKind("test/Å.pdf.jpg"),"");
for(const ext of ["TXT","log","md","Csv"])assert.equal(documentKind("a."+ext),"editText");
assert.equal(lineEndings("a\r\nb","one\ntwo\n"),"one\r\ntwo\r\n");
assert.equal(lineEndings("a\nb","ä\n"),"ä\n");
