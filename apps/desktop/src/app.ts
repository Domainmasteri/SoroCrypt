import {documentKind,lineEndings,PdfView} from "./documents.js";
import {matches} from "./search.js";
type Item = { path:string; size:number; directory:boolean };
type Reply = { revision:string; pdf:string; location:string; vaultId:string;format:string;method:string; session:string; items:Item[]; size:number; count:number; chunked:boolean;
  readonly:boolean; error?:string; text?:string; png?:string; done:number; total:number };
type Params = Record<string,unknown>;
declare global {
  interface Window {__TAURI__:{
    core:{invoke<T>(cmd:string,args:Params):Promise<T>};
    event:{listen(name:string,fn:(event:{payload:{paths:string[]}})=>void):Promise<unknown>};
  }}
}
const catalogs:Record<string,Record<string,string>>=await (await fetch("./locales.json")).json();
const get=(id:string)=>document.getElementById(id)!;
const input=(id:string)=>get(id) as HTMLInputElement;
const text=(id:string,value:string)=>get(id).textContent=value;
const language=input("language"),theme=input("theme"),query=input("query");
const t=(key:string)=>catalogs[language.value][key]??catalogs.en[key]??tError();
function tError():string{return catalogs.en.error;}
const dialog=get("dialog") as HTMLDialogElement;
const invoke=window.__TAURI__.core.invoke;
const choose=(kind:string)=>invoke<string[]>("choose",{kind});
const call=(op:string,args:Params={})=>invoke<Reply>("execute",{request:{op,session:state?.session??"",...args}});
const parent=(path:string)=>path.split("/").slice(0,-1).join("/");
const base=(path:string)=>path.split(/[\\/]/).pop()!;
const join=(dir:string,name:string)=>dir?dir+"/"+name:name;
const home=()=>state===null;
let state:Reply|null=null;
let creating=false, busy=false, grid=false, epoch=0, revision=0, idle=0, lastTouch=0;
let folder="", history=[""], position=0, visible:Item[]=[];
const selected=new Set<string>();
const cache=new Map<string,Reply>();
let clip:{op:string,paths:string[]}|null=null,anchor="",vaultPath="";
const viewer=get("viewer") as HTMLDialogElement;
const writes=["rename-vault","relocate","duplicate","destroy","files","tree","mkdir","move","rename","delete","change-password"];
function status(key="",error=false){
  text("status",key?t(key):"");
  get("status").classList.toggle("error",error);
}
function button(label:string,fn:()=>void){
  const b=document.createElement("button");
  b.type="button";b.textContent=label;b.onclick=fn;return b;
}
function bytes(n:number){
  const i=Math.min(3,Math.max(0,Math.floor(Math.log2(n||1)/10)));
  return (n/1024**i).toLocaleString(language.value,{maximumFractionDigits:1})+" "+["B","KiB","MiB","GiB"][i];
}
function activity(){
  clearTimeout(idle);
  idle=window.setTimeout(()=>lock(),300000);
  if(state && Date.now()-lastTouch>5000){
    lastTouch=Date.now();
    const version=epoch;
    void call("touch").then(reply=>{if(version===epoch&&reply.error==="locked")lock()});
  }
}
function clearPasswords(){
  for(const id of ["password","repeat"]){input(id).value="";input(id).type="password";}
  input("show").checked=false;
  (get("strength") as HTMLMeterElement).value=0;
}
function lock(){
  closeDoc();clip=null;anchor=vaultPath="";viewer.close();resetMedia();observer.disconnect();pendingThumbs.clear();
  epoch++;revision++;state=null;busy=false;cache.clear();selected.clear();visible=[];
  history=[""];position=0;folder="";query.value="";
  dialog.close();get("fields").replaceChildren();
  for(const id of ["items","crumbs","tree","info","vaultName","amount","question"])get(id).replaceChildren();
  get("progress").hidden=true;
  input("previews").checked=false;
  clearTimeout(idle);
  void call("lock");
  start(false);status("locked");
}
function savedList(key:string):string[]{
  try{return JSON.parse(localStorage.getItem(key)??"[]")}catch{return []}
}
function save(key:string,path:string,remove=false){
  const paths=savedList(key).filter(p=>p!==path);
  if(!remove)paths.unshift(path);
  localStorage.setItem(key,JSON.stringify(paths.slice(0,10)));
  saved();
}
function saved(){
  const target=get("saved");target.replaceChildren();
  if(!input("remember").checked)return;
  for(const key of ["favorites","recent"]){
    const paths=savedList(key);
    if(!paths.length)continue;
    const h=document.createElement("h2");h.textContent=t(key);target.append(h);
    for(const path of paths){
      const row=document.createElement("div");row.className="bar";
      const b=button(base(path),()=>{start(false);input("path").value=path;input("password").focus()});
      b.title=path;
      const fav=savedList("favorites").includes(path);
      const star=button(fav?"★":"☆",()=>save("favorites",path,fav));star.title=t("favorites");
      row.append(b,star,button(t("forget"),()=>{save("recent",path,true);save("favorites",path,true)}));target.append(row);
    }
  }
}
let keyfile="";
function credentials(){
  const only=creating&&input("method").value==="key";
  for(const name of ["password","repeat"]){
    input(name).disabled=only;
    if(only)input(name).value="";
    input(name).required=creating&&!only;
  }
  input("generate").disabled=only;
  get("methodLabel").hidden=!creating;
}
input("method").onchange=credentials;
async function pickKey(generate:boolean){
  const version=epoch;
  const [path]=await choose(generate?"save":"file");
  if(!path||version!==epoch)return "";
  const target=generate&&!path.endsWith(".sorokey")?path+".sorokey":path;
  if(generate){
    const reply=await call("keygen",{path:target});
    if(reply.error){status(reply.error,true);return ""}
  }
  return version===epoch?target:"";
}
for(const id of ["key","keygen"])get(id).onclick=async()=>{
  keyfile=keyfile&&id==="key"?"":await pickKey(id==="keygen");
  text("keyName",base(keyfile));
  if(keyfile&&creating&&input("method").value==="password")input("method").value="and";
  credentials();
};
function start(create:boolean){
  keyfile="";text("keyName","");input("method").value="password";
  creating=create;clearPasswords();status();
  input("path").value=input("title").value="";
  input("readonly").checked=false;
  get("side").hidden=get("manager").hidden=true;
  get("homeNav").hidden=get("login").hidden=false;
  for(const id of ["generate","creation","confirmation"])get(id).hidden=!create;
  get("ro").hidden=get("file").hidden=create;
  input("title").required=input("repeat").required=create;
  input("submit").disabled=false;credentials();
  for(const id of ["open","create"])get(id).setAttribute("aria-pressed",String((id==="create")===create));
  text("location",t(create?"location":"vault"));
  text("passwordLabel",t(create?"newPassword":"password"));
  text("heading",t(create?"create":"open"));text("submit",get("heading").textContent!);saved();
}
function updateButtons(){
  document.querySelectorAll<HTMLButtonElement>("[data-op]").forEach(b=>{
    const op=b.dataset.op!;
    b.disabled=busy||(op==="change-password"&&!!state&&state.method!=="password")||!!(state?.readonly&&writes.includes(op))||
      (["rename"].includes(op)&&selected.size!==1)||
      (["delete","selected","move","duplicate"].includes(op)&&selected.size===0);
  });
  input("all").checked=visible.length>0&&selected.size===visible.length;
  text("amount",selected.size+" / "+visible.length);
}
function go(path:string,push=true){
  if(push&&folder!==path){history=history.slice(0,position+1);history.push(path);position++;}
  folder=path;query.value="";selected.clear();render();
}
function icon(item:Item){
  const svg=document.createElementNS("http://www.w3.org/2000/svg","svg");
  svg.setAttribute("viewBox","0 0 24 24");svg.setAttribute("aria-hidden","true");
  const path=document.createElementNS(svg.namespaceURI,"path");
  path.setAttribute("fill","none");path.setAttribute("stroke","currentColor");path.setAttribute("stroke-width","1.7");
  path.setAttribute("d",item.directory?"M2 5h8l2 3h10v12H2z":/\.(png|webp|jpe?g)$/i.test(item.path)?
    "M3 4h18v16H3z M3 17l6-6 4 4 3-3 5 5 M15 8h2":"M5 2h10l4 4v16H5z M14 2v6h5 M8 12h8 M8 16h6");
  svg.append(path);return svg;
}
const pendingThumbs=new Set<HTMLElement>();
const observer=new IntersectionObserver(entries=>{
  for(const entry of entries){
    const el=entry.target as HTMLElement;
    if(entry.isIntersecting&&el.isConnected)pendingThumbs.add(el);
    else {pendingThumbs.delete(el);el.querySelector("img,pre")?.remove();}
  }
  void previews();
});
let previewsRunning=false,mediaRev=0,current="",zoom=1;
function resetMedia(){mediaRev++;current="";text("media","");text("caption","")}
viewer.onclose=()=>{resetMedia();void previews()};
get("dismiss").onclick=()=>viewer.close();
async function show(path:string){
  if(!state||busy||!input("previews").checked)return;
  const rev=++mediaRev;
  current=path;zoom=1;text("caption",path);text("media",t("busy"));
  if(!viewer.open)viewer.showModal();
  await call("cancel-preview");
  while(previewsRunning&&rev===mediaRev)await new Promise(r=>setTimeout(r,25));
  if(rev!==mediaRev)return;
  const reply=await call("preview",{other:path});
  if(rev!==mediaRev||!viewer.open)return;
  if(reply.error==="busyError"){setTimeout(()=>{if(rev===mediaRev)void show(path)},100);return}
  if(reply.png){
    const image=new Image();image.alt=path;image.src="data:image/png;base64,"+reply.png;
    image.onwheel=e=>{e.preventDefault();zoom=Math.max(1,Math.min(6,zoom*(e.deltaY<0?1.2:1/1.2)));image.style.width=zoom*100+"%";image.style.height=zoom*100+"%"};
    get("media").replaceChildren(image);
  }else text("media",reply.text??t(reply.error??"previewError"));
}
function step(n:number){
  const images=visible.filter(e=>!e.directory&&/\.(png|jpe?g|webp)$/i.test(e.path));
  if(images.length)void show(images[(images.findIndex(x=>x.path===current)+n+images.length)%images.length].path);
}
get("next").onclick=()=>step(1);get("prev").onclick=()=>step(-1);
viewer.onkeydown=e=>{if(e.key==="ArrowLeft")step(-1);if(e.key==="ArrowRight")step(1)};
async function previews(){
  if(previewsRunning||busy||docWindow.open||viewer.open||!input("previews").checked||!state)return;
  previewsRunning=true;
  const rev=revision;
  try{
    while(pendingThumbs.size&&!busy&&!docWindow.open&&!viewer.open&&rev===revision){
      const el=pendingThumbs.values().next().value!;
      pendingThumbs.delete(el);
      if(!el.isConnected||el.querySelector("img,pre"))continue;
      const path=el.dataset.preview!;
      const result=cache.get(path)??await call("thumb",{other:path});
      if(rev!==revision||busy||!el.isConnected)return;
      if(result.error)continue;
      if(cache.size>=20)cache.delete(cache.keys().next().value!);
      cache.set(path,result);
      if(result.png){
        const img=new Image();img.alt="";img.src="data:image/png;base64,"+result.png;el.append(img);
      }else if(result.text){
        const pre=document.createElement("pre");pre.textContent=result.text;el.append(pre);
      }
    }
  }finally{previewsRunning=false;if(rev!==revision)void previews();}
}
function render(){
  if(!state)return;
  revision++;observer.disconnect();pendingThumbs.clear();if(previewsRunning)void call("cancel-preview");
  get("side").hidden=get("manager").hidden=false;get("homeNav").hidden=get("login").hidden=true;
  text("info",vaultPath+" · "+state.format+" · "+t(state.method)+" · "+(state.items.length-state.count)+" "+t("folder")+" · "+t(state.chunked?"chunked":"single")+" · "+state.count+" "+t("count")+" · "+bytes(state.size)+(state.readonly?" · "+t("readonly"):""));
  const tree=get("tree"),crumbs=get("crumbs");
  tree.replaceChildren();crumbs.replaceChildren();
  for(const path of ["",...state.items.filter(e=>e.directory).map(e=>e.path).sort()]){
    const b=button(path?"▸ "+path:t("root"),()=>go(path));
    b.setAttribute("aria-current",String(path===folder));tree.append(b);
  }
  crumbs.append(button(t("root"),()=>go("")));
  if(folder)folder.split("/").forEach((part,i)=>crumbs.append(button(part,()=>go(folder.split("/").slice(0,i+1).join("/")))));
  input("back").disabled=!position;input("forward").disabled=position===history.length-1;input("up").disabled=!folder;
  const lang=language.value,needle=query.value;
  const collator=new Intl.Collator(lang,{numeric:true});
  const by=input("sort").value;
  visible=state.items.filter(e=>matches(e.path,folder,needle,input("scope").value));
  visible.sort((a,b)=>(by==="size"?a.size-b.size:by==="type"?Number(b.directory)-Number(a.directory)||
    collator.compare(base(a.path).split(".").pop()!,base(b.path).split(".").pop()!):0)||collator.compare(a.path,b.path));
  text("layout",t(grid?"rows":"grid"));
  const list=get("items");list.replaceChildren();list.classList.toggle("grid",grid);
  if(!visible.length)list.textContent=t("empty");
  for(const item of visible){
    const li=document.createElement("li"),box=document.createElement("input"),size=document.createElement("span");
    box.type="checkbox";box.checked=selected.has(item.path);box.setAttribute("aria-label",item.path);
    box.onchange=()=>{if(box.checked)selected.add(item.path);else selected.delete(item.path);updateButtons()};
    const b=button(needle?item.path:base(item.path),()=>{});
    b.onclick=e=>{
      if(e.shiftKey&&anchor){
        const a=visible.findIndex(x=>x.path===anchor),z=visible.indexOf(item);
        if(a>=0)visible.slice(Math.min(a,z),Math.max(a,z)+1).forEach(x=>selected.add(x.path));
        render();return;
      }
      anchor=item.path;
      if(e.ctrlKey||e.metaKey||!item.directory)box.click();else go(item.path);
    };
    b.ondblclick=()=>{if(!item.directory)void (documentKind(item.path)?openDoc(item.path):show(item.path))};
    if(needle)li.append(button(t("containing"),()=>go(parent(item.path))));
    size.textContent=item.directory?t("folder"):bytes(item.size);
    li.append(box,icon(item),b,size);
    if(input("previews").checked&&(grid||input("listThumb").checked)&&!item.directory&&/\.(jpe?g|png|webp|txt|md|log|csv)$/i.test(item.path))li.dataset.preview=item.path;
    if(li.dataset.preview)observer.observe(li);
    const kind=documentKind(item.path);
    if(!item.directory&&kind)li.append(button(t(kind==="editText"&&state.readonly?"readText":kind),()=>void openDoc(item.path)));
    else if(!item.directory&&input("previews").checked)li.append(button(t("previews"),()=>void show(item.path)));
    li.oncontextmenu=e=>{
      e.preventDefault();if(busy)return;
      if(!box.checked){selected.clear();selected.add(item.path);render();}
      get("fields").replaceChildren();text("question",base(item.path));get("accept").hidden=true;
      for(const op of ["selected","rename","move","duplicate","delete"]){
        if(!document.querySelector<HTMLButtonElement>('[data-op="'+op+'"]')!.disabled)
          get("fields").append(button(t(op),()=>{dialog.close();void action(op)}));
      }
      dialog.showModal();
    };
    list.append(li);
  }
  updateButtons();void previews();
}
async function run(op:string,args:Params={}){
  if(busy)return;
  busy=true;updateButtons();input("submit").disabled=true;
  const version=epoch,startTime=performance.now();
  const disable=Array.from(document.querySelectorAll<HTMLInputElement>("#login input,#login button,#homeNav button,#language"));
  disable.forEach(el=>el.disabled=true);
  get("progress").hidden=false;status("busy");text("rate","");
  const meter=document.querySelector("progress")!;meter.removeAttribute("value");
  const timer=setInterval(async()=>{
    const r=await call("progress");
    if(version!==epoch||!busy||!r.total)return;
    meter.max=r.total;meter.value=r.done;
    const speed=r.done*1000/(performance.now()-startTime);
    if(speed>0)text("rate",bytes(speed)+"/s · "+Math.ceil(Math.max(0,r.total-r.done)/speed)+" s");
  },400);
  try{
    if(previewsRunning)await call("cancel-preview");
    while(previewsRunning)await new Promise(resolve=>setTimeout(resolve,30));
    if(version!==epoch)return;
    const pending=call(op,args);delete args.password;delete args.next;
    const result=await pending;
    if(version!==epoch)return;
    if(op==="destroy"){
      if(!result.error){save("favorites",vaultPath,true);save("recent",vaultPath,true)}
      lock();status(result.error??"done",!!result.error);return;
    }
    if(result.error){
      if(result.error==="locked"||(result.error==="changed"&&op!=="save-text"))lock();
      if(op==="save-text")text("docMessage",t(result.error==="limit"?"docLimit":result.error));
      status(result.error,true);return;
    }
    state=result;
    if(op==="save-text")closeDoc();
    if(op==="rename-vault"||op==="relocate"){
      const old=vaultPath;
      vaultPath=result.location;
      text("vaultName",base(vaultPath));
      if(input("remember").checked){
        for(const key of ["favorites","recent"]){
          const paths=savedList(key).map(p=>p===old?vaultPath:p);
          localStorage.setItem(key,JSON.stringify([...new Set(paths)]));
        }
      }
    }
    if(op==="open"||op==="create"){
      const path=vaultPath=String(args.path);
      input("previews").checked=localStorage.getItem("preview."+result.vaultId)==="1";
      if(input("remember").checked)save("recent",path);
      text("vaultName",base(path));input("path").value=input("title").value="";
      activity();
    }
    selected.clear();cache.clear();render();status("done");
  }catch{if(version===epoch)status("error",true);}
  finally{
    clearInterval(timer);
    disable.forEach(el=>el.disabled=false);credentials();
    if(version===epoch){busy=false;input("submit").disabled=false;get("progress").hidden=true;updateButtons();void previews();}
  }
}
async function ask(key:string,fields:HTMLElement[]=[],extra=""){
  const version=epoch;
  text("question",t(key)+(extra?" · "+extra:""));get("fields").replaceChildren(...fields);
  get("accept").hidden=false;
  dialog.returnValue="";dialog.showModal();
  await new Promise(resolve=>dialog.addEventListener("close",resolve,{once:true}));
  get("fields").replaceChildren();text("question","");
  return dialog.returnValue==="yes"&&version===epoch;
}
function field(key:string,password=false){
  const el=document.createElement("input");el.required=true;el.autocomplete="off";
  el.type=password?"password":"text";el.placeholder=t(key);el.setAttribute("aria-label",t(key));return el;
}
async function action(op:string){
  const version=epoch;
  if(!state||busy)return;
  const paths=[...selected],src=paths[0];
  if(op==="rename-vault"){
    const name=field("title");name.value=base(vaultPath);
    if(await ask(op,[name],vaultPath))await run(op,{name:name.value,confirm:true});
  }else if(op==="relocate"){
    const [where]=await choose("folder");
    if(!where||version!==epoch)return;
    const other=join(where,base(vaultPath));
    if(await ask(op,[],other+" · "+t("retain")))await run(op,{other,confirm:true});
  }else if(op==="destroy"){
    const confirm=field("title");
    if(await ask(op,[confirm],vaultPath+" · "+bytes(state.size)+" · "+t("loss"))&&confirm.value===base(vaultPath))
      await run(op,{name:confirm.value,confirm:true});
  }else if(op==="copy"){
    const [other]=await choose("save");
    if(other&&version===epoch)await run("convert",{other,chunked:state.chunked});
  }else if(op==="rekey"){
    const method=input("method").cloneNode(true) as HTMLSelectElement;
    method.removeAttribute("id");
    const next=field("newPassword",true),repeat=field("repeat",true);
    method.onchange=()=>{next.disabled=repeat.disabled=method.value==="key";next.value=repeat.value=""};
    const layout=input("storage").cloneNode(true) as HTMLSelectElement;layout.removeAttribute("id");
    if(!await ask(op,[method,layout,next,repeat],t("keyWarn")))return;
    if(method.value!=="key"&&(next.value!==repeat.value||[...next.value].length<12))return status("mismatch",true);
    const keyfile=method.value==="password"?"":await pickKey(false);
    if(version!==epoch||(!keyfile&&method.value!=="password"))return;
    const [other]=await choose("save");
    if(other&&version===epoch)await run(op,{other,keyfile,method:method.value,chunked:layout.value==="chunked",next:next.value});
    next.value=repeat.value="";
  }else if(op==="files"||op==="tree"){
    const sources=await choose(op==="files"?"files":"folder");
    if(version===epoch&&sources.length)await run("import",{other:folder,paths:sources});
  }else if(op==="selected"||op==="export"||op==="convert"){
    const layout=input("storage").cloneNode(true) as HTMLSelectElement;
    layout.removeAttribute("id");layout.value=state.chunked?"single":"chunked";
    if(!await ask(op==="convert"?"convert":"destination",op==="convert"?[layout]:[]))return;
    const [other]=await choose("save");
    if(other&&version===epoch)await run(op==="convert"?op:"export",{other,paths:op==="selected"?paths:[],chunked:layout.value==="chunked"});
  }else if(op==="delete"){
    if(await ask("confirm",[],paths.slice(0,4).join(", ")))await run(op,{paths,confirm:true});
  }else if(op==="move"||op==="duplicate"){
    const dir=document.createElement("select"),conflict=document.createElement("select"),name=field("mkdir");
    name.required=false;
    const label=document.createElement("label");label.textContent=t("conflicts");label.append(conflict);
    for(const mode of ["cancel","both","skip"])conflict.add(new Option(t(mode),mode));
    dir.add(new Option(t("root"),""));
    for(const entry of state.items)if(entry.directory)dir.add(new Option(entry.path,entry.path));
    dir.value=folder;
    if(await ask(op==="move"?"moveHere":"copyHere",[dir,name,label],String(paths.length)))
      await run(op==="move"?"move-to":op,{paths,other:dir.value,name:name.value,conflict:conflict.value});
  }else if(op==="mkdir"||op==="rename"){
    const name=field(op);if(op==="rename")name.value=base(src);
    if(await ask(op,[name])){
      if(/[/\\]/.test(name.value))return status("invalid",true);
      await run(op,{paths,name:name.value,other:op==="mkdir"?folder:join(parent(src),name.value)});
    }
  }else if(op==="change-password"){
    const next=field("newPassword",true),repeat=field("repeat",true);
    if(!await ask(op,[next,repeat]))return;
    if(next.value!==repeat.value||[...next.value].length<12)return status("mismatch",true);
    const args={next:next.value};next.value=repeat.value="";await run(op,args);
  }else await run(op);
}
const docWindow=get("document") as HTMLDialogElement;
const editor=get("editor") as HTMLTextAreaElement;
let book:PdfView|undefined,docVersion=0,docPath="",stamp="",original="";
function closeDoc(){
  docVersion++;
  if(docWindow.open)docWindow.close();
  book?.close();book=undefined;
  editor.value=original=docPath=stamp="";
  text("docTitle","");text("docMessage","");
  get("pdfBar").hidden=editor.hidden=get("saveDoc").hidden=true;
}
function dirty(){return !!stamp&&editor.value!==original.replace(/\r\n?/g,"\n")}
async function leaveDoc(){
  if(!busy&&(!dirty()||await ask("discard"))){closeDoc();void previews()}
}
docWindow.oncancel=e=>{e.preventDefault();void leaveDoc()};
get("leaveDoc").onclick=()=>void leaveDoc();
editor.oninput=()=>{input("saveDoc").disabled=!dirty();text("docMessage",dirty()?t("draft"):"")};
get("saveDoc").onclick=async()=>{
  if(!dirty()||busy||state?.readonly)return;
  const version=docVersion;
  editor.readOnly=true;
  text("docMessage",t("busy"));
  await run("save-text",{other:docPath,text:lineEndings(original,editor.value),revision:stamp});
  if(version===docVersion)editor.readOnly=false;
};
async function turn(delta:number){
  const version=docVersion;
  try{await book?.draw(delta,Number(input("zoomPDF").value))}
  catch{if(docVersion===version)text("docMessage",t("pdfError"))}
}
get("prevPage").onclick=()=>void turn(-1);
get("nextPage").onclick=()=>void turn(1);
input("zoomPDF").onchange=()=>void turn(0);
docWindow.onkeydown=e=>{
  if(book&&["ArrowLeft","ArrowRight"].includes(e.key))void turn(e.key==="ArrowLeft"?-1:1);
  if((e.ctrlKey||e.metaKey)&&e.key==="s"){e.preventDefault();get("saveDoc").click()}
};
async function openDoc(path:string){
  if(!state||busy||docWindow.open)return;
  closeDoc();
  const version=docVersion;
  const pdf=documentKind(path)==="readPDF";
  docPath=path;text("docTitle",path);text("docMessage",t("busy"));docWindow.showModal();
  try{
    if(previewsRunning)await call("cancel-preview");
    while(previewsRunning&&version===docVersion)await new Promise(r=>setTimeout(r,25));
    if(version!==docVersion)return;
    const result=await call(pdf?"read-pdf":"read-text",{other:path});
    if(version!==docVersion)return;
    if(result.error){text("docMessage",t(result.error==="limit"?"docLimit":result.error));return}
    text("docMessage","");
    if(pdf){
      input("zoomPDF").value="100";
      book=new PdfView(get("paper"),(n,total)=>{
        get("pdfBar").hidden=false;
        text("pageNumber",n+" / "+total);
        input("prevPage").disabled=n===1;input("nextPage").disabled=n===total;
      });
      await book.open(result.pdf);
    }else{
      stamp=result.revision;original=result.text??"";
      editor.value=original;editor.hidden=false;editor.readOnly=state.readonly;
      get("saveDoc").hidden=state.readonly;input("saveDoc").disabled=true;
      editor.focus();
    }
  }catch{if(version===docVersion)text("docMessage",t(pdf?"pdfError":"textError"))}
}
get("login").onsubmit=e=>{
  e.preventDefault();
  let path=input("path").value;
  if(creating){
    const name=input("title").value;
    if(/[\\/:]/.test(name)||name==="."||name==="..")return status("invalid",true);
    path=join(path,name.endsWith(".soro")?name:name+".soro");
    if((input("method").value==="password")===!!keyfile)return status("unlock",true);
    if(input("method").value!=="key"&&(input("password").value!==input("repeat").value||[...input("password").value].length<12))return status("mismatch",true);
  }
  const args={path,method:input("method").value,keyfile,password:input("password").value,readonly:input("readonly").checked,chunked:input("storage").value==="chunked"};
  keyfile="";text("keyName","");clearPasswords();void run(creating?"create":"open",args);
};
input("password").oninput=()=>{
  const pw=input("password").value;
  (get("strength") as HTMLMeterElement).value=Math.min(4,Math.floor(Math.min(pw.length,new Set(pw).size*2)/5));
};
get("generate").onclick=()=>{
  // Eight independent 16-bit pronounceable groups (128 random bits).
  const a="bcdfghjklmnprstv",b="aeiouy";
  const phrase=Array.from(crypto.getRandomValues(new Uint16Array(8)),n=>
    a[n&15]+b[(n>>4)&3]+a[(n>>6)&15]+b[(n>>10)&3]+a[(n>>12)&15]).join("-");
  input("password").value=input("repeat").value=phrase;
  input("password").dispatchEvent(new Event("input"));
};
input("show").onchange=()=>{for(const id of ["password","repeat"])input(id).type=input("show").checked?"text":"password";};
for(const kind of ["file","folder"])get(kind).onclick=async()=>{
  const version=epoch;const [path]=await choose(kind);if(path&&version===epoch)input("path").value=path;
};
for(const op of ["open","create"])get(op).onclick=()=>{if(!busy)start(op==="create")};
get("lock").onclick=lock;get("cancel").onclick=()=>void call("cancel");
get("layout").onclick=()=>{grid=!grid;render()};
get("back").onclick=()=>go(history[--position],false);
get("forward").onclick=()=>go(history[++position],false);
get("up").onclick=()=>go(parent(folder));
query.oninput=()=>{selected.clear();render()};
input("all").onchange=()=>{selected.clear();if(input("all").checked)visible.forEach(e=>selected.add(e.path));render()};
input("scope").onchange=()=>{selected.clear();render()};
input("scale").oninput=()=>get("items").style.setProperty("--tile",input("scale").value+"px");
get("scale").setAttribute("aria-label",t("grid"));
input("listThumb").onchange=render;
input("sort").onchange=render;
input("previews").onchange=()=>{if(state)localStorage.setItem("preview."+state.vaultId,input("previews").checked?"1":"0");cache.clear();render()};
input("remember").checked=localStorage.remember==="1";
input("remember").onchange=()=>{
  localStorage.remember=input("remember").checked?"1":"0";
  if(!input("remember").checked){localStorage.removeItem("recent");localStorage.removeItem("favorites");}
  saved();
};
for(const [code,m] of Object.entries(catalogs))(language as unknown as HTMLSelectElement).add(new Option(m.name,code));
language.value=[localStorage.language,...navigator.languages.map(s=>s.split("-")[0]),"en"].find(k=>Object.hasOwn(catalogs,k));
function translate(){
  document.documentElement.lang=language.value;
  document.querySelectorAll<HTMLElement>("[data-t]").forEach(el=>el.textContent=t(el.dataset.t!));
  document.querySelectorAll<HTMLButtonElement>("[data-op]").forEach(b=>{
    b.textContent=t(b.dataset.op!);b.onclick=()=>void action(b.dataset.op!);
  });
  for(const id of ["back","forward","up","sort","layout"])get(id).title=t(id);
  query.placeholder=t("search");query.setAttribute("aria-label",t("search"));
  if(home())start(creating);else render();
}
language.onchange=()=>{localStorage.language=language.value;translate()};
theme.value=localStorage.theme||"auto";
document.documentElement.dataset.theme=theme.value;
theme.onchange=()=>document.documentElement.dataset.theme=localStorage.theme=theme.value;
for(const event of ["pointerdown","keydown","input"])document.addEventListener(event,activity);
document.addEventListener("keydown",e=>{
  if(!state)return;
  const mod=e.ctrlKey||e.metaKey;
  if(mod&&e.key.toLowerCase()==="l"){e.preventDefault();lock();return;}
  if(dialog.open||viewer.open||docWindow.open||busy)return;
  if(e.target instanceof HTMLInputElement&&e.target.type!=="checkbox")return;
  if(mod&&!state.readonly&&["c","x","v"].includes(e.key)){
    e.preventDefault();
    if(e.key==="v"){
      if(clip){const {op,paths}=clip;clip=null;void run(op,{paths,other:folder});}
    }else if(selected.size)clip={op:e.key==="x"?"move-to":"duplicate",paths:[...selected]};
    return;
  }
  if(mod&&e.key==="a"){e.preventDefault();input("all").checked=false;input("all").click();}
  if(mod&&e.key==="f"){e.preventDefault();query.focus();}
  if(e.key==="Backspace")get("up").click();
  if(e.key==="Delete"||e.key==="F2")document.querySelector<HTMLButtonElement>(e.key==="Delete"?'[data-op="delete"]':'[data-op="rename"]')!.click();
});
window.addEventListener("pagehide",lock);
document.addEventListener("visibilitychange",()=>{
  if(document.hidden&&state)lock();
});
void window.__TAURI__.event.listen("tauri://drag-drop",async e=>{
  if(state&&!busy&&!state.readonly&&await ask("import",[],String(e.payload.paths.length)))await run("import",{other:folder,paths:e.payload.paths});
});
translate();
