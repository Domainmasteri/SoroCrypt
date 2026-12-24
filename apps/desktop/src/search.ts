export function matches(path:string,folder:string,query:string,scope:string) {
  const slash=path.lastIndexOf("/");
  if(!query||scope==="here"){
    if((slash<0?"":path.slice(0,slash))!==folder)return false;
  }else if(scope!=="everywhere"&&folder&&!path.startsWith(folder+"/"))return false;
  return !query||path.slice(slash+1).toLowerCase().includes(query.toLowerCase());
}
