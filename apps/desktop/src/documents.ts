export function documentKind(path:string){
  return /\.pdf$/i.test(path)?"readPDF":/\.(txt|csv|md|log)$/i.test(path)?"editText":"";
}
export function lineEndings(raw:string,edited:string){
  const first=raw.match(/\r\n|\r|\n/);
  return edited.replace(/\n/g,first?.[0]??"\n");
}

type Page = {getViewport(options:{scale:number}):{width:number,height:number};
  render(options:unknown):{promise:Promise<void>; cancel():void};cleanup():void};
type Book = {numPages:number;getPage(n:number):Promise<Page>};
type Task = {promise:Promise<Book>;destroy():Promise<void>};

export class PdfView {
  private task?:Task;
  private book?:Book;
  private rendering?:ReturnType<Page["render"]>;
  private revision=0;
  private index=1;
  private stopped=false;
  constructor(private paper:HTMLElement,private report:(page:number,count:number)=>void){}
  async open(data:string){
    const module="./pdfjs/pdf.js";
    const pdf=await import(module);
    if(this.stopped)return;
    pdf.GlobalWorkerOptions.workerSrc=new URL("./pdfjs/pdf.worker.js",import.meta.url).href;
    const bytes=Uint8Array.from(atob(data),c=>c.charCodeAt(0));
    const task:Task=pdf.getDocument({data:bytes,isEvalSupported:false,useWasm:false,
      disableFontFace:true,enableXfa:false,maxImageSize:20000000,stopAtErrors:true});
    this.task=task;
    this.book=await task.promise;
    await this.draw(0,100);
  }
  async draw(delta:number,zoom:number){
    if(!this.book||this.stopped)return;
    const rev=++this.revision;
    this.rendering?.cancel();
    this.index=Math.max(1,Math.min(this.book.numPages,this.index+delta));
    this.report(this.index,this.book.numPages);
    const page=await this.book.getPage(this.index);
    if(rev!==this.revision)return;
    const unit=page.getViewport({scale:1});
    const scale=Math.min((this.paper.clientWidth||900)*zoom/100/unit.width,3000/Math.max(unit.width,unit.height));
    if(!Number.isFinite(scale)||scale<=0)throw Error();
    const viewport=page.getViewport({scale});
    const canvas=document.createElement("canvas");
    canvas.width=Math.ceil(viewport.width);canvas.height=Math.ceil(viewport.height);
    this.paper.replaceChildren(canvas);
    const render=this.rendering=page.render({canvas,canvasContext:canvas.getContext("2d"),viewport});
    try{await render.promise;}catch(err){if(rev===this.revision)throw err}
    finally{if(this.rendering===render){this.rendering=undefined;page.cleanup()}}
  }
  close(){
    this.stopped=true;this.revision++;
    this.rendering?.cancel();
    this.paper.replaceChildren();
    void this.task?.destroy().catch(()=>{});
  }
}
