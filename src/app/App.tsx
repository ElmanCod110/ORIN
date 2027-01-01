import {useCallback,useEffect,useMemo,useRef,useState} from "react";
import type {ReactNode} from "react";
import {Activity,Cpu,RefreshCw,Search,ShieldCheck,SquareActivity,Monitor,Database,Wifi,Thermometer,Layers,MemoryStick,HardDrive,Sun,Moon,PanelLeftClose,PanelLeftOpen,ChevronRight,X} from "lucide-react";
import {Area,AreaChart,CartesianGrid,ResponsiveContainer,Tooltip,XAxis,YAxis} from "recharts";
import {getDashboardData,getProcessList,getSystemDetails,getIntelligenceFeed,getResourceInspection,terminateProcess} from "../services/system";
import type {DashboardData,ProcessInfo,ProcessSnapshot,SystemDetails,IntelligenceFeed,ResourceId,ResourceInspection} from "../types/system";

type Page="overview"|"processes"|"insights"|"details";
type Point={time:string;cpu:number;memory:number};
const SAMPLE_MS=1000,PROCESS_SAMPLE_MS=2000,HISTORY_LIMIT=60;
const bytes=(n:number)=>{if(!Number.isFinite(n)||n<0)return "—";const u=["B","KB","MB","GB","TB","PB"];let i=0,v=n;while(v>=1024&&i<u.length-1){v/=1024;i++;}return v.toFixed(i?1:0)+" "+u[i];};
const processMemory=(process:ProcessInfo):string=>process.started_at_epoch_seconds===0?"Unavailable":bytes(process.memory_bytes);
const pct=(n:number,total:number)=>total>0?(n/total*100).toFixed(1)+"%":"—";
const metric=(v:DashboardData["snapshot"]["cpu_usage_percent"])=>v.status==="available"?v.value:null;
const clock=(value:number)=>value?new Date(value*1000).toLocaleTimeString([],{hour:"2-digit",minute:"2-digit",second:"2-digit"}):"—";

export default function App(){
 const [page,setPage]=useState<Page>("overview"),[data,setData]=useState<DashboardData|null>(null),[processList,setProcessList]=useState<ProcessInfo[]>([]), [processSnapshotStatus,setProcessSnapshotStatus]=useState<ProcessSnapshot["status"]>("failed"),[processSnapshotMessage,setProcessSnapshotMessage]=useState<string|null>(null),[details,setDetails]=useState<SystemDetails|null>(null),[intelligence,setIntelligence]=useState<IntelligenceFeed|null>(null);
 const [history,setHistory]=useState<Point[]>([]),[query,setQuery]=useState(""),[loading,setLoading]=useState(true),[processLoading,setProcessLoading]=useState(false),[detailsLoading,setDetailsLoading]=useState(false);
 const [error,setError]=useState<string|null>(null),[detailsError,setDetailsError]=useState<string|null>(null),[intelligenceError,setIntelligenceError]=useState<string|null>(null),[updated,setUpdated]=useState<Date|null>(null),[cpuReady,setCpuReady]=useState(false),[processCpuReady,setProcessCpuReady]=useState(false);
 const [theme,setTheme]=useState(()=>document.documentElement.dataset.theme??"dark");
 useEffect(()=>{document.documentElement.dataset.theme=theme;try{localStorage.setItem("orin-theme",theme);}catch{}},[theme]);
 const [sidebarCollapsed,setSidebarCollapsed]=useState(false);
 const [selectedResource,setSelectedResource]=useState<ResourceId|null>(null),[resourceInspection,setResourceInspection]=useState<ResourceInspection|null>(null),[resourceLoading,setResourceLoading]=useState(false),[resourceError,setResourceError]=useState<string|null>(null);
 const [selectedProcess,setSelectedProcess]=useState<ProcessInfo|null>(null),[drawerOpen,setDrawerOpen]=useState(false),[processActionLoading,setProcessActionLoading]=useState(false),[processActionError,setProcessActionError]=useState<string|null>(null);
 const resourceRequest=useRef(0);
 const inFlight=useRef(false),processInFlight=useRef(false),detailsInFlight=useRef(false),intelligenceInFlight=useRef(false),hasBaseline=useRef(false),processSamples=useRef(0);
 const refresh=useCallback(async()=>{
  if(inFlight.current||document.visibilityState!=="visible")return;
  inFlight.current=true;
  try{const next=await getDashboardData(),hadBaseline=hasBaseline.current;setData(next);setUpdated(new Date());setError(null);if(hadBaseline)setCpuReady(true);hasBaseline.current=true;
   const c=metric(next.snapshot.cpu_usage_percent),m=metric(next.snapshot.memory_usage_percent);
   if(hadBaseline&&c!==null&&m!==null)setHistory(old=>[...old,{time:new Date(next.snapshot.observed_at).toLocaleTimeString([],{minute:"2-digit",second:"2-digit"}),cpu:c,memory:m}].slice(-HISTORY_LIMIT));
  }catch(e){setError(e instanceof Error?e.message:"Unable to collect system data.");}
  finally{setLoading(false);inFlight.current=false;}
 },[]);
 const refreshProcessList=useCallback(async()=>{if(processInFlight.current||document.visibilityState!=="visible")return;processInFlight.current=true;setProcessLoading(true);try{const next=await getProcessList();setProcessSnapshotStatus(next.status);setProcessSnapshotMessage(next.message);if(next.status==="complete"){setProcessList(next.processes);processSamples.current+=1;if(processSamples.current>=2)setProcessCpuReady(true);}else{processSamples.current=0;setProcessCpuReady(false);}setError(null);}catch(e){setError(e instanceof Error?e.message:"Unable to collect process list.");}finally{setProcessLoading(false);processInFlight.current=false;}},[]);
 const refreshIntelligence=useCallback(async()=>{if(intelligenceInFlight.current)return;intelligenceInFlight.current=true;try{setIntelligence(await getIntelligenceFeed());setIntelligenceError(null);}catch(e){setIntelligenceError(e instanceof Error?e.message:"Unable to read the local event timeline.");}finally{intelligenceInFlight.current=false;}},[]);
 const refreshDetails=useCallback(async()=>{if(detailsInFlight.current)return;detailsInFlight.current=true;setDetailsLoading(true);setDetailsError(null);try{setDetails(await getSystemDetails());}catch(e){setDetailsError(e instanceof Error?e.message:"Unable to read hardware inventory.");}finally{setDetailsLoading(false);detailsInFlight.current=false;}},[]);
 const openResource=useCallback(async(id:ResourceId)=>{
  const request=++resourceRequest.current;
  setPage("overview");setSelectedResource(id);setSelectedProcess(null);setProcessActionError(null);
  setResourceInspection(null);setResourceError(null);setResourceLoading(true);setDrawerOpen(true);
  try{const result=await getResourceInspection(id);if(request===resourceRequest.current)setResourceInspection(result);}
  catch(e){if(request===resourceRequest.current)setResourceError(e instanceof Error?e.message:"Unable to inspect this resource.");}
  finally{if(request===resourceRequest.current)setResourceLoading(false);}
 },[]);
 const openProcess=useCallback((process:ProcessInfo)=>{resourceRequest.current+=1;setSelectedProcess(process);setSelectedResource(null);setResourceError(null);setProcessActionError(null);setDrawerOpen(true);},[]);
 const closeInspector=useCallback(()=>setDrawerOpen(false),[]);
 const endSelectedProcess=useCallback(async()=>{
  if(!selectedProcess||processActionLoading)return;
  const target=selectedProcess;
  if(!window.confirm("End "+target.name+" (PID "+target.pid+")? This will stop the process and may cause unsaved work to be lost."))return;
  setProcessActionLoading(true);setProcessActionError(null);
  try{await terminateProcess(target.pid,target.started_at_epoch_seconds);setDrawerOpen(false);setSelectedProcess(null);await refreshProcessList();}
  catch(e){setProcessActionError(e instanceof Error?e.message:"Unable to end this process.");}
  finally{setProcessActionLoading(false);}
 },[selectedProcess,processActionLoading,refreshProcessList]);
 useEffect(()=>{if(!drawerOpen)return;const onKey=(event:KeyboardEvent)=>{if(event.key==="Escape")closeInspector();};window.addEventListener("keydown",onKey);return()=>window.removeEventListener("keydown",onKey);},[drawerOpen,closeInspector]);
 useEffect(()=>{if(!selectedProcess)return;const latest=processList.find(p=>p.pid===selectedProcess.pid&&p.started_at_epoch_seconds===selectedProcess.started_at_epoch_seconds);if(latest)setSelectedProcess(latest);},[processList,selectedProcess]);
 useEffect(()=>{void refresh();const id=window.setInterval(()=>void refresh(),SAMPLE_MS);const onVisible=()=>{if(document.visibilityState==="visible")void refresh();};document.addEventListener("visibilitychange",onVisible);return()=>{window.clearInterval(id);document.removeEventListener("visibilitychange",onVisible);};},[page,refresh]);
 useEffect(()=>{if(page==="details"&&!details&&!detailsLoading)void refreshDetails();},[page,details,detailsLoading,refreshDetails]);
 useEffect(()=>{if(page!=="insights")return;void refreshIntelligence();const id=window.setInterval(()=>void refreshIntelligence(),5000);return()=>window.clearInterval(id);},[page,refreshIntelligence]);
 useEffect(()=>{if(page!=="processes")return;void refreshProcessList();const id=window.setInterval(()=>{if(document.visibilityState==="visible")void refreshProcessList();},PROCESS_SAMPLE_MS);return()=>window.clearInterval(id);},[page,refreshProcessList]);
 const processes=useMemo(()=>{const filtered=processList.filter(p=>p.name.toLowerCase().includes(query.toLowerCase()));const depth=(p:ProcessInfo)=>{let level=0,parent=p.parent_pid,seen=new Set<number>();while(parent!==null&&level<8&&!seen.has(parent)){seen.add(parent);const ancestor=processList.find(x=>x.pid===parent);if(!ancestor)break;level++;parent=ancestor.parent_pid;}return level;};return filtered.sort((left,right)=>depth(left)-depth(right)||left.name.localeCompare(right.name));},[processList,query]);
 const snapshot=data?.snapshot,processCount=processList.length>0?processList.length:null,cpu=snapshot&&cpuReady?metric(snapshot.cpu_usage_percent):null,memory=snapshot?metric(snapshot.memory_usage_percent):null;
 const resourceValues:Record<ResourceId,string>={
  cpu:cpu===null?"—":cpu.toFixed(1)+"%",
  memory:memory===null?"—":memory.toFixed(1)+"%",
  storage:details?details.disks.length+" volumes":"Inspect",
  network:details?details.networks.length+" interfaces":"Inspect",
  gpu:details?details.wmi.graphics.length+" adapters":"Inspect"
 };
 const title=page==="overview"?"System overview":page==="processes"?"Process activity":page==="insights"?"System intelligence":"System details";
 const subtitle=page==="overview"?"A live reading of what your machine is doing.":page==="processes"?"See how running workloads relate to one another.":page==="insights"?"A clearer story of what changed, and what may be connected.":"A hardware-level inventory collected directly from Windows.";
 return <><main className="orin-shell"><aside className={"rail"+(sidebarCollapsed?" collapsed":"")}>
  <div className="rail-top"><div className="identity"><div className="identity-mark"><img src="/favicon.png" alt=""/></div><span>ORIN</span></div><button className="sidebar-toggle" onClick={()=>setSidebarCollapsed(v=>!v)} aria-label={sidebarCollapsed?"Expand sidebar":"Collapse sidebar"} title={sidebarCollapsed?"Expand sidebar":"Collapse sidebar"}>{sidebarCollapsed?<PanelLeftOpen size={16}/>:<PanelLeftClose size={16}/>}</button></div><div className="rail-rule"/>
  <button className="rail-search" onClick={()=>setPage("processes")}><Search size={14}/><span>Search processes...</span><kbd>Ctrl K</kbd></button>
  <div className="rail-caption">MONITOR</div>
  <button className={"rail-link "+(page==="overview"?"selected":"")} onClick={()=>setPage("overview")}><SquareActivity/><span>Overview</span><i/></button>
  <button className={"rail-link "+(page==="processes"?"selected":"")} onClick={()=>setPage("processes")}><Cpu/><span>Processes</span><i/></button>
  <button className={"rail-link "+(page==="insights"?"selected":"")} onClick={()=>setPage("insights")}><Activity/><span>Insights</span><i/></button>
  <button className={"rail-link "+(page==="details"?"selected":"")} onClick={()=>setPage("details")}><Layers/><span>Details</span><i/></button>
  <div className="rail-resource-group"><div className="rail-caption">RESOURCES</div>
   <SidebarResource icon={<Cpu/>} label="Processor" value={resourceValues.cpu} selected={selectedResource==="cpu"} onClick={()=>void openResource("cpu")}/>
   <SidebarResource icon={<MemoryStick/>} label="Memory" value={resourceValues.memory} selected={selectedResource==="memory"} onClick={()=>void openResource("memory")}/>
   <SidebarResource icon={<HardDrive/>} label="Storage" value={resourceValues.storage} selected={selectedResource==="storage"} onClick={()=>void openResource("storage")}/>
   <SidebarResource icon={<Wifi/>} label="Network" value={resourceValues.network} selected={selectedResource==="network"} onClick={()=>void openResource("network")}/>
   <SidebarResource icon={<Monitor/>} label="Graphics" value={resourceValues.gpu} selected={selectedResource==="gpu"} onClick={()=>void openResource("gpu")}/>
  </div>
  <div className="rail-bottom"><div className="rail-caption">VERSION 0.3.1</div><div className="rail-status"><span/> LOCAL SESSION</div></div>
 </aside><section className="workspace">
  <header className="masthead"><div><div className="overline"><span>PERSONAL SYSTEM INTELLIGENCE</span><b> / </b> WINDOWS</div><h1>{title}<span className="title-period">.</span></h1><p className="intro">{subtitle}</p></div>
   <div className="mast-actions"><div className="live-state"><span className="live-dot"/>{error?"COLLECTOR ISSUE":"LIVE"}<small>{updated?updated.toLocaleTimeString():"—"}</small></div><button className="icon-button" onClick={()=>setTheme(theme==="dark"?"light":"dark")} aria-label={theme==="dark"?"Switch to light theme":"Switch to dark theme"} title={theme==="dark"?"Light theme":"Dark theme"}>{theme==="dark"?<Sun size={16}/>:<Moon size={16}/>}</button><button className="icon-button" onClick={()=>page==="details"?void refreshDetails():page==="processes"?void refreshProcessList():page==="insights"?void refreshIntelligence():void refresh()} aria-label="Refresh"><RefreshCw size={15}/></button></div>
  </header>
  {error&&page!=="details"&&<div className="notice"><ShieldCheck size={16}/><span>{error}</span></div>}
  {error&&page==="details"&&<div className="notice"><ShieldCheck size={16}/><span>Live telemetry unavailable: {error}</span></div>}
  <div className="page-stage" key={page}>
   {page==="overview"&&<Overview snapshot={snapshot} processCount={processCount} cpu={cpu} memory={memory} history={history} loading={loading} onOpenResource={openResource}/>} 
   {page==="processes"&&<Processes processes={processes} count={processList.length} loading={processLoading} snapshotStatus={processSnapshotStatus} snapshotMessage={processSnapshotMessage} query={query} setQuery={setQuery} cpuReady={processCpuReady} onSelectProcess={openProcess}/>} 
   {page==="insights"&&<Insights data={intelligence} loading={!intelligence&&!intelligenceError} error={intelligenceError} onRefresh={()=>void refreshIntelligence()}/>}
   {page==="details"&&<Details data={details} loading={detailsLoading} error={detailsError} onRefresh={()=>void refreshDetails()} cpuUsage={data?metric(data.snapshot.cpu_usage_percent):null} cpuSampleIntervalMs={data?.snapshot.cpu_sample_interval_ms??null}/>}
  </div>
  <footer className="page-foot"><span>ORIN / SYSTEM INTELLIGENCE / 0.3.1</span><span>OBSERVE <i>—</i> UNDERSTAND</span></footer>
 </section></main><InspectorDrawer open={drawerOpen} resource={resourceInspection} resourceLoading={resourceLoading} resourceError={resourceError} process={selectedProcess} processCpuReady={processCpuReady} processActionLoading={processActionLoading} processActionError={processActionError} onClose={closeInspector} onRefresh={()=>{if(selectedResource)void openResource(selectedResource);}} onTerminate={()=>void endSelectedProcess()}/></>;
}

function Overview({snapshot,processCount,cpu,memory,history,loading,onOpenResource}:{snapshot:DashboardData["snapshot"]|undefined;processCount:number|null;cpu:number|null;memory:number|null;history:Point[];loading:boolean;onOpenResource:(id:ResourceId)=>void}){
 return <>
  <section className="readings"><Metric label="PROCESSOR" symbol="01" value={cpu===null?"—":cpu.toFixed(1)} unit={cpu===null?"":"%"} note="Windows processor time" percent={cpu} onClick={()=>onOpenResource("cpu")}/><Metric label="MEMORY" symbol="02" value={memory===null?"—":memory.toFixed(1)} unit={memory===null?"":"%"} note={snapshot?bytes(snapshot.memory_used_bytes)+" USED / "+bytes(snapshot.memory_total_bytes):"Awaiting sample"} percent={memory} onClick={()=>onOpenResource("memory")}/><Metric label="PROCESSES" symbol="03" value={processCount===null?"—":String(processCount)} unit="" note="Last process scan" percent={null}/><Metric label="CPU SAMPLE" symbol="04" value={snapshot?.cpu_sample_interval_ms===null||snapshot?.cpu_sample_interval_ms===undefined?"—":(snapshot.cpu_sample_interval_ms/1000).toFixed(2)} unit={snapshot?.cpu_sample_interval_ms===null||snapshot?.cpu_sample_interval_ms===undefined?"":"s"} note="Actual counter interval" percent={null}/></section>
  <div className="section-heading"><div><span className="section-index">A / 01</span><h2>Performance trace</h2></div><span className="section-meta">1 SECOND INTERVAL <i/> LAST 60 SAMPLES</span></div>
  <section className="trace-panel"><div className="trace-legend"><span><i className="legend-cpu"/> CPU</span><span><i className="legend-memory"/> MEMORY</span><span className="trace-unit">UTILIZATION / %</span></div>
   <div className="trace-chart">{history.length>1?<ResponsiveContainer width="100%" height="100%"><AreaChart data={history} margin={{top:12,right:8,left:-24,bottom:0}}><defs><linearGradient id="orinCpuFill" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stopColor="var(--accent)" stopOpacity={.35}/><stop offset="100%" stopColor="var(--accent)" stopOpacity={0}/></linearGradient><linearGradient id="orinMemoryFill" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stopColor="var(--accent2)" stopOpacity={.25}/><stop offset="100%" stopColor="var(--accent2)" stopOpacity={0}/></linearGradient></defs><CartesianGrid stroke="var(--edge)" strokeDasharray="2 6" vertical={false}/><XAxis dataKey="time" hide/><YAxis domain={[0,100]} tick={{fill:"var(--muted)",fontSize:10}} axisLine={false} tickLine={false}/><Tooltip contentStyle={{background:"var(--bg)",border:"1px solid var(--edge)",borderRadius:10,color:"var(--text)",fontSize:11}}/><Area type="monotone" dataKey="cpu" name="CPU" stroke="var(--accent)" strokeWidth={1.7} fill="url(#orinCpuFill)" isAnimationActive={false} dot={false}/><Area type="monotone" dataKey="memory" name="Memory" stroke="var(--accent2)" strokeWidth={1.5} fill="url(#orinMemoryFill)" isAnimationActive={false} dot={false}/></AreaChart></ResponsiveContainer>:<div className="trace-empty"><Activity size={19}/><b>{loading?"ACQUIRING FIRST SAMPLE":"COLLECTING PERFORMANCE DATA"}</b><span>History builds as measurements arrive.</span></div>}</div>
   <div className="trace-foot"><span>LOCAL · EPHEMERAL HISTORY</span><span>{history.length.toString().padStart(2,"0")} / 60 POINTS</span></div>
  </section>
  <div className="section-heading process-heading"><div><span className="section-index">A / 02</span><h2>System state</h2></div><span className="section-meta">LIVE TELEMETRY</span></div>
  <section className="state-strip"><div><span>COLLECTOR</span><b>{snapshot?"OPERATIONAL":"INITIALIZING"}</b></div><div><span>MEMORY CAPACITY</span><b>{snapshot?bytes(snapshot.memory_total_bytes):"—"}</b></div><div><span>RUNNING PROCESSES</span><b>{processCount===null?"OPEN PROCESSES":String(processCount)}</b></div><div><span>DATA MODEL</span><b>SCHEMA 1</b></div></section>
 </>;
}
function Processes({processes,count,loading,snapshotStatus,snapshotMessage,query,setQuery,cpuReady,onSelectProcess}:{processes:ProcessInfo[];count:number;loading:boolean;snapshotStatus:ProcessSnapshot["status"];snapshotMessage:string|null;query:string;setQuery:(s:string)=>void;cpuReady:boolean;onSelectProcess:(process:ProcessInfo)=>void}){
 return <><div className="section-heading page-section-heading"><div><span className="section-index">B / 01</span><h2>Running processes</h2></div><span className="section-meta">LIVE PROCESS SNAPSHOT</span></div><section className="process-panel">
  <div className="process-toolbar"><div><b>PROCESS ACTIVITY</b><span>{count} DETECTED</span></div><label className="process-search"><Search size={14}/><input value={query} onChange={e=>setQuery(e.target.value)} placeholder="Filter processes"/></label></div>
  <div className="process-table-wrap"><table className="process-table"><thead><tr><th>PROCESS / HIERARCHY</th><th>PID</th><th>PARENT</th><th>CPU</th><th>MEMORY</th><th>START TIME</th></tr></thead><tbody>
   {processes.length?processes.map(p=>{let depth=0,parent=p.parent_pid,seen=new Set<number>();while(parent!==null&&depth<8&&!seen.has(parent)){seen.add(parent);const ancestor=processes.find(x=>x.pid===parent);if(!ancestor)break;depth++;parent=ancestor.parent_pid;}return <tr key={p.pid+"-"+p.started_at_epoch_seconds} className="process-row" role="button" tabIndex={0} onClick={()=>onSelectProcess(p)} onKeyDown={e=>{if(e.key==="Enter"||e.key===" "){e.preventDefault();onSelectProcess(p);}}}><td style={{paddingLeft:(14+depth*15)+"px"}}><span className="process-glyph">{p.name.slice(0,1).toUpperCase()||"?"}</span><b className="process-name">{p.name||"Unknown process"}</b></td><td className="numeric">{p.pid}</td><td className="numeric parent-number">{p.parent_pid??"—"}</td><td className="numeric cpu-number">{cpuReady&&p.cpu_usage_percent!==null?p.cpu_usage_percent.toFixed(1):"—"}{cpuReady&&p.cpu_usage_percent!==null&&<small>%</small>}</td><td className="numeric">{processMemory(p)}</td><td className="numeric time-number">{clock(p.started_at_epoch_seconds)}</td></tr>}):<tr><td colSpan={6} className="table-empty">{loading?"READING PROCESS TABLE":"NO MATCHING PROCESSES"}</td></tr>}
  </tbody></table></div><div className="process-foot"><span>SHOWING {processes.length} OF {count}</span><span>{snapshotStatus.toUpperCase()} SNAPSHOT{snapshotMessage?" · "+snapshotMessage:""} · CPU NORMALIZED TO TOTAL LOGICAL PROCESSOR CAPACITY</span></div>
 </section></>;
}
function Insights({data,loading,error,onRefresh}:{data:IntelligenceFeed|null;loading:boolean;error:string|null;onRefresh:()=>void}){
 const processSummaries=data?.process_intelligence?.summaries??[];
 return <><div className="insight-intro"><div><span className="section-index">D / 01</span><h2>Your system's recent story</h2><p>ORIN keeps a local record of notable changes. It looks for timing patterns, not unquestionable causes.</p><small>{data?.diagnostics_status??"Windows diagnostics have not been collected yet."}</small></div><button className="outline-action" onClick={onRefresh}>REFRESH STORY</button></div>
  {error&&<div className="notice"><ShieldCheck size={16}/><span>{error}</span></div>}
  <div className="insight-grid">
   <section className="insight-panel"><div className="insight-panel-head"><div><span className="section-index">01 / HISTORY</span><h3>What happened</h3></div><span>{data?.events.length??0} EVENTS</span></div>
    {loading?<div className="insight-empty">GATHERING YOUR SYSTEM'S STORY…</div>:data?.events.length?<div className="event-list">{data.events.map(event=><article className="event-item" key={event.id}><span className={"event-marker "+event.severity}/><div className="event-copy"><div><b>{event.title}</b><time>{new Date(event.occurred_at).toLocaleString()}</time></div><p>{event.detail}</p></div></article>)}</div>:<div className="insight-empty"><b>Nothing unusual has happened yet.</b><span>As ORIN observes your system, meaningful changes will appear here. Process start and stop events are collected while the Processes page is active.</span></div>}
   </section>
   <section className="insight-panel"><div className="insight-panel-head"><div><span className="section-index">02 / CONNECTIONS</span><h3>What may be connected</h3></div><span>{data?.correlations.length??0} PATTERNS</span></div>
    {data?.correlations.length?<div className="correlation-list">{data.correlations.map(item=><article className="correlation-item" key={item.id}><div className="correlation-title"><b>{item.title}</b><span className={"confidence "+item.confidence}>{item.confidence==="high"?"strong evidence":item.confidence==="moderate"?"moderate evidence":"limited evidence"}</span></div><p>{item.explanation}</p><ul>{item.evidence.map((line,i)=><li key={i}>{line}</li>)}</ul></article>)}</div>:<div className="insight-empty"><b>Insufficient evidence to determine the cause.</b><span>ORIN needs a recent complete process CPU sample or selected Windows diagnostic evidence near a sustained pressure episode. Timing alone is never treated as proof of causation.</span></div>}
   </section>
  </div>
  <section className="insight-panel process-intelligence-panel">
   <div className="insight-panel-head"><div><span className="section-index">03 / PROCESS INTELLIGENCE</span><h3>Patterns in observed workloads</h3></div><span>{data?.process_intelligence?.process_count??0} PROCESSES</span></div>
   <p className="process-intelligence-note">A rolling {data?.process_intelligence?.window_minutes??15}-minute view of processes ORIN actually sampled. Collection runs while the Processes page is active; a missing sample is never interpreted as zero activity.</p>
   {loading?<div className="insight-empty">ANALYZING PROCESS OBSERVATIONS…</div>:processSummaries.length?<div className="process-intelligence-list">{processSummaries.map(item=><article className="process-intelligence-item" key={item.pid+"-"+item.process_started_at}>
    <div className="process-intelligence-title"><div><b>{item.name}</b><span>PID {item.pid}</span></div><span className={"confidence "+item.coverage}>{item.coverage} coverage</span></div>
    <p>{item.findings.join(" · ")}</p>
    <div className="process-intelligence-metrics">
     <div><span>Average CPU</span><b>{item.cpu_average_percent===null?"Unavailable":item.cpu_average_percent.toFixed(1)+"%"}</b></div>
     <div><span>Peak CPU</span><b>{item.cpu_peak_percent===null?"Unavailable":item.cpu_peak_percent.toFixed(1)+"%"}</b></div>
     <div><span>Average memory</span><b>{bytes(item.memory_average_bytes)}</b></div>
     <div><span>Peak memory</span><b>{bytes(item.memory_peak_bytes)}</b></div>
     <div><span>Observations</span><b>{item.sample_count} total / {item.cpu_sample_count} CPU</b></div>
     <div><span>Observed span</span><b>{Math.round(item.observation_span_seconds)} sec</b></div>
    </div>
    <small className="process-intelligence-time">{new Date(item.first_observed_at).toLocaleTimeString()} — {new Date(item.last_observed_at).toLocaleTimeString()}</small>
   </article>)}</div>:<div className="insight-empty"><b>No process behavior patterns yet.</b><span>Open the Processes page and leave it active while ORIN gathers repeated observations. The summaries will appear only when enough evidence is available.</span></div>}
  </section>
  <div className="insight-footnote">LOCAL ONLY · EVIDENCE STRENGTH IS NOT CAUSAL CONFIDENCE · CORRELATIONS ARE HEURISTIC, NOT DIAGNOSES</div>
 </>;
}
function Details({data,loading,error,onRefresh,cpuUsage,cpuSampleIntervalMs}:{data:SystemDetails|null;loading:boolean;error:string|null;onRefresh:()=>void;cpuUsage:number|null;cpuSampleIntervalMs:number|null}){
 if(loading&&!data)return <div className="details-loading"><div className="loading-mark"/><b>READING HARDWARE INVENTORY</b><span>Querying CPU, memory, storage, network and available sensors.</span></div>;
 if(error&&!data)return <div className="details-error"><b>INVENTORY COLLECTION FAILED</b><span>{error}</span><button onClick={onRefresh}>TRY AGAIN</button></div>;
 if(!data)return null;
 const mem=data.memory,usedDisk=data.disks.reduce((n,d)=>n+(d.total_bytes-d.available_bytes),0),totalDisk=data.disks.reduce((n,d)=>n+d.total_bytes,0);
 return <>
  <div className="details-intro"><div><span className="section-index">C / 01</span><h2>Hardware inventory</h2><p>Collected {new Date(data.collected_at).toLocaleString()} · On-demand snapshot</p></div><button className="outline-action" onClick={onRefresh} disabled={loading}><RefreshCw size={13}/> {loading?"READING INVENTORY":"REFRESH INVENTORY"}</button></div>
  {error&&<div className="notice"><ShieldCheck size={16}/><span>Refresh failed; showing the previous inventory: {error}</span></div>}
  <section className="details-grid">
   <DetailCard icon={<Monitor/>} index="01" title="Operating system"><DetailRow label="Operating system" value={data.os.name}/><DetailRow label="Version" value={data.os.version}/><DetailRow label="Kernel" value={data.os.kernel}/><DetailRow label="Computer name" value={data.os.host_name}/><DetailRow label="Architecture" value={data.os.architecture}/></DetailCard>
   <DetailCard icon={<Cpu/>} index="02" title="Processor"><DetailRow label="Model" value={data.cpu.brand}/><DetailRow label="Vendor" value={data.cpu.vendor_id}/><DetailRow label="Logical processors" value={String(data.cpu.logical_processors)}/><DetailRow label="Physical cores" value={data.cpu.physical_cores===null?"Unavailable":String(data.cpu.physical_cores)}/><DetailRow label="Reported frequency" value={data.cpu.frequency_mhz?data.cpu.frequency_mhz.toLocaleString()+" MHz":"Unavailable"}/><DetailRow label="Current usage" value={cpuUsage===null?"Unavailable":cpuUsage.toFixed(1)+"%"}/><DetailRow label="Sample interval" value={cpuSampleIntervalMs===null?"Unavailable":(cpuSampleIntervalMs/1000).toFixed(2)+" s"}/><div className="core-list"><div className="core-list-title">LOGICAL PROCESSOR ACTIVITY</div>{data.cpu.cores.map((core,i)=><div className="core-row" key={core.name+i}><span>{core.name||("CPU "+(i+1))}</span><div className="core-track"><i style={{width:Math.max(0,Math.min(100,core.usage_percent))+"%"}}/></div><b>{core.usage_percent.toFixed(1)}%</b></div>)}</div></DetailCard>
   <DetailCard icon={<MemoryStick/>} index="03" title="Memory"><DetailRow label="Installed / visible RAM" value={bytes(mem.total_bytes)}/><DetailRow label="In use" value={bytes(mem.used_bytes)}/><DetailRow label="Available" value={bytes(mem.available_bytes)}/><DetailRow label="Utilization" value={pct(mem.used_bytes,mem.total_bytes)}/><DetailRow label="Swap total" value={bytes(mem.swap_total_bytes)}/><DetailRow label="Swap used" value={bytes(mem.swap_used_bytes)}/><div className="capacity-track"><i style={{width:pct(mem.used_bytes,mem.total_bytes)}}/></div></DetailCard>
   <DetailCard icon={<Database/>} index="04" title="Storage devices">{data.disks.length?data.disks.map((d,i)=><div className="inventory-item" key={d.mount_point+i}><div><b>{d.name||"Disk"}</b><small>{d.mount_point+" · "+d.file_system+(d.removable?" · REMOVABLE":"")}</small></div><strong>{bytes(d.total_bytes-d.available_bytes)} <small>/ {bytes(d.total_bytes)}</small></strong><div className="capacity-track"><i style={{width:pct(d.total_bytes-d.available_bytes,d.total_bytes)}}/></div><small>{bytes(d.available_bytes)} available</small></div>):<EmptyInfo text="No storage devices were returned by the system API."/>}{data.disks.length>0&&<DetailRow label="Total capacity" value={bytes(totalDisk)}/>}{data.disks.length>0&&<DetailRow label="Total occupied" value={bytes(usedDisk)}/>}</DetailCard>
   <DetailCard icon={<Wifi/>} index="05" title="Network interfaces">{data.networks.length?data.networks.map(n=><div className="inventory-item" key={n.name}><div><b>{n.name}</b><small>{"RX "+bytes(n.received_bytes)+" · TX "+bytes(n.transmitted_bytes)}</small></div><small>ALL-TIME COUNTERS</small><DetailRow label="Received total" value={bytes(n.total_received_bytes)}/><DetailRow label="Sent total" value={bytes(n.total_transmitted_bytes)}/></div>):<EmptyInfo text="No network interfaces were returned."/>}</DetailCard>
   <DetailCard icon={<Thermometer/>} index="06" title="Thermal sensors">{data.sensors.length?data.sensors.map((s,i)=><DetailRow key={s.label+i} label={s.label||"Sensor"} value={(s.temperature_celsius===null?"Unavailable":s.temperature_celsius.toFixed(1)+" °C")+(s.max_temperature_celsius===null?"":" / max "+s.max_temperature_celsius.toFixed(1)+" °C")}/>):<EmptyInfo text="No temperature sensors are exposed to this application on this system. This does not mean the hardware has no sensors."/>}</DetailCard>
   <DetailCard icon={<Monitor/>} index="07" title="Computer / firmware"><DetailRow label="WMI inventory" value={data.wmi.status}/><DetailRow label="Manufacturer" value={data.wmi.computer?.manufacturer??"Unavailable"}/><DetailRow label="Model" value={data.wmi.computer?.model??"Unavailable"}/><DetailRow label="System type" value={data.wmi.computer?.system_type??"Unavailable"}/><DetailRow label="Motherboard" value={data.wmi.motherboard?.product??"Unavailable"}/><DetailRow label="Board manufacturer" value={data.wmi.motherboard?.manufacturer??"Unavailable"}/><DetailRow label="Board version" value={data.wmi.motherboard?.version??"Unavailable"}/><DetailRow label="BIOS vendor" value={data.wmi.bios?.manufacturer??"Unavailable"}/><DetailRow label="BIOS version" value={data.wmi.bios?.version??"Unavailable"}/><DetailRow label="BIOS release" value={data.wmi.bios?.release_date??"Unavailable"}/></DetailCard>
   <DetailCard icon={<Cpu/>} index="08" title="CPU packages (WMI)">{data.wmi.processors.length?data.wmi.processors.map((p,i)=><div className="inventory-item" key={p.socket||p.name||i}><div><b>{p.name??"Processor package "+(i+1)}</b><small>{p.manufacturer??"Manufacturer unavailable"} · {p.socket??"Socket unavailable"}</small></div><DetailRow label="Physical cores" value={p.cores===null?"Unavailable":String(p.cores)}/><DetailRow label="Logical processors" value={p.logical_processors===null?"Unavailable":String(p.logical_processors)}/><DetailRow label="Current / max clock" value={(p.current_clock_mhz??"—")+" / "+(p.max_clock_mhz??"—")+" MHz"}/><DetailRow label="L2 / L3 cache" value={(p.l2_cache_kb??"—")+" / "+(p.l3_cache_kb??"—")+" KB"}/></div>):<EmptyInfo text="WMI did not return CPU package details."/>}</DetailCard>
   <DetailCard icon={<Monitor/>} index="09" title="Graphics adapters">{data.wmi.graphics.length?data.wmi.graphics.map((g,i)=><div className="inventory-item" key={g.name||i}><div><b>{g.name??"Graphics adapter "+(i+1)}</b><small>{g.video_processor??"Video processor unavailable"}</small></div><DetailRow label="Dedicated memory (WMI)" value={g.adapter_memory_bytes===null?"Unavailable":bytes(g.adapter_memory_bytes)}/><DetailRow label="Driver" value={g.driver_version??"Unavailable"}/><DetailRow label="Current resolution" value={g.resolution??"Unavailable"}/><DetailRow label="Refresh rate" value={g.refresh_rate_hz===null?"Unavailable":g.refresh_rate_hz+" Hz"}/></div>):<EmptyInfo text="WMI did not return a graphics adapter. Some drivers do not expose all GPU fields."/>}</DetailCard>
   <DetailCard icon={<MemoryStick/>} index="10" title="Physical memory modules">{data.wmi.memory_modules.length?data.wmi.memory_modules.map((m,i)=><div className="inventory-item" key={m.device_locator||m.bank_label||i}><div><b>{m.device_locator??m.bank_label??"Memory module "+(i+1)}</b><small>{m.manufacturer??"Manufacturer unavailable"} · {m.part_number??"Part number unavailable"}</small></div><DetailRow label="Capacity" value={m.capacity_bytes===null?"Unavailable":bytes(m.capacity_bytes)}/><DetailRow label="Speed / configured" value={(m.speed_mhz??"—")+" / "+(m.configured_speed_mhz??"—")+" MHz"}/><DetailRow label="Form factor code" value={m.form_factor===null?"Unavailable":String(m.form_factor)}/></div>):<EmptyInfo text="WMI did not expose individual RAM module details on this system."/>}</DetailCard>
   <DetailCard icon={<HardDrive/>} index="11" title="Physical disk hardware">{data.wmi.disk_devices.length?data.wmi.disk_devices.map((d,i)=><div className="inventory-item" key={d.model||i}><div><b>{d.model??"Physical drive "+(i+1)}</b><small>{d.manufacturer??"Manufacturer unavailable"} · {d.interface_type??"Interface unavailable"}</small></div><DetailRow label="Capacity" value={d.size_bytes===null?"Unavailable":bytes(d.size_bytes)}/><DetailRow label="Media type" value={d.media_type??"Unavailable"}/><DetailRow label="Firmware" value={d.firmware_revision??"Unavailable"}/></div>):<EmptyInfo text="WMI did not return physical disk device details."/>}</DetailCard>
  </section>
  <div className="details-disclaimer">DATA SOURCE: WINDOWS SYSTEM INTERFACES VIA RUST / SYSINFO + WMI. VALUES DEPEND ON WHAT THE OS AND HARDWARE EXPOSE; UNAVAILABLE FIELDS ARE NOT ESTIMATED.</div>
 </>;
}

function SidebarResource({icon,label,value,selected,onClick}:{icon:ReactNode;label:string;value:string;selected:boolean;onClick:()=>void}){
 return <button className={"rail-resource"+(selected?" selected":"")} onClick={onClick}><span className="rail-resource-icon">{icon}</span><span className="rail-resource-copy"><span><b>{label}</b><small>{value}</small></span><ChevronRight size={13}/></span></button>;
}
function InspectorDrawer({open,resource,resourceLoading,resourceError,process,processCpuReady,processActionLoading,processActionError,onClose,onRefresh,onTerminate}:{open:boolean;resource:ResourceInspection|null;resourceLoading:boolean;resourceError:string|null;process:ProcessInfo|null;processCpuReady:boolean;processActionLoading:boolean;processActionError:string|null;onClose:()=>void;onRefresh:()=>void;onTerminate:()=>void}){
 const title=process?.name??resource?.title??"Resource details";
 const subtitle=process?"PROCESS INSPECTOR":"RESOURCE INSPECTOR";
 return <>
  <button className={"drawer-backdrop"+(open?" open":"")} onClick={onClose} aria-label="Close details panel" tabIndex={open?0:-1}/>
  <aside className={"inspector-drawer"+(open?" open":"")} aria-label={title} aria-hidden={!open}>
   <header className="drawer-head"><div><span className="drawer-eyebrow">{subtitle}</span><h2>{title}</h2></div><button className="icon-button" onClick={onClose} aria-label="Close inspector"><X size={17}/></button></header>
   <div className="drawer-body">
    {process&&<><div className="drawer-summary"><span className="drawer-process-mark">{process.name.slice(0,1).toUpperCase()||"?"}</span><div><b>{process.name}</b><small>Process ID {process.pid}</small></div></div>
     <div className="drawer-metrics"><DrawerMetric label="Process ID" value={String(process.pid)}/><DrawerMetric label="Parent PID" value={process.parent_pid===null?"Unavailable":String(process.parent_pid)}/><DrawerMetric label="CPU usage" value={processCpuReady&&process.cpu_usage_percent!==null?process.cpu_usage_percent.toFixed(1)+"%":"Unavailable"}/><DrawerMetric label="Memory" value={bytes(process.memory_bytes)}/><DrawerMetric label="Started" value={clock(process.started_at_epoch_seconds)}/></div>
     <div className="drawer-note"><b>Process information</b><span>Values come from the current Windows process snapshot. Ending a process is immediate and may cause unsaved work to be lost.</span></div>
     {processActionError&&<div className="drawer-error">{processActionError}</div>}
    </>}
    {!process&&resourceLoading&&<div className="drawer-state"><div className="loading-mark"/><b>Collecting resource details</b><span>Reading the latest information exposed by Windows.</span></div>}
    {!process&&!resourceLoading&&resourceError&&<div className="drawer-state drawer-state-error"><b>Unable to inspect resource</b><span>{resourceError}</span><button className="outline-action" onClick={onRefresh}>Try again</button></div>}
    {!process&&!resourceLoading&&!resourceError&&resource&&<>
     <div className="drawer-summary"><span className="resource-status-dot"/><div><b>{resource.summary}</b><small>Updated {new Date(resource.collected_at).toLocaleTimeString()}</small></div><span className={"drawer-status "+resource.status}>{resource.status}</span></div>
     <div className="drawer-metrics">{resource.metrics.map((item,i)=><DrawerMetric key={item.label+i} label={item.label} value={item.value} detail={item.detail??undefined}/>)}</div>
     {resource.items.length>0?<section className="drawer-section"><div className="drawer-section-heading"><h3>Components</h3><span>{resource.items.length}</span></div>{resource.items.map((item,i)=><article className="drawer-item" key={item.title+i}><div><b>{item.title}</b>{item.subtitle&&<small>{item.subtitle}</small>}</div><div className="drawer-item-metrics">{item.metrics.map((m,j)=><div key={m.label+j}><span>{m.label}</span><b>{m.value}</b>{m.detail&&<small>{m.detail}</small>}</div>)}</div></article>)}</section>:<div className="drawer-empty">No component details were returned by the system.</div>}
     {resource.note&&<div className="drawer-note"><b>Data notes</b><span>{resource.note}</span></div>}
    </>}
   </div>
   <footer className="drawer-foot">{process?<><span>Actions require your confirmation.</span><button className="danger-action" onClick={onTerminate} disabled={processActionLoading}>{processActionLoading?"Ending…":"End process"}</button></>:<><span>On-demand system inspection</span><button className="outline-action" onClick={onRefresh} disabled={resourceLoading}><RefreshCw size={13}/> Refresh</button></>}</footer>
  </aside>
 </>;
}
function DrawerMetric({label,value,detail}:{label:string;value:string;detail?:string}){return <div className="drawer-metric"><span>{label}</span><b>{value}</b>{detail&&<small>{detail}</small>}</div>;}

function Metric({label,symbol,value,unit,note,percent,onClick}:{label:string;symbol:string;value:string;unit:string;note:string;percent:number|null;onClick?:()=>void}){return <button type="button" className={"reading"+(onClick?" reading-interactive":"")} onClick={onClick} disabled={!onClick} aria-label={onClick?"Inspect "+label.toLowerCase():label}><div className="reading-head"><span>{symbol}</span><b>{label}</b></div><div className="reading-value">{value}<small>{unit}</small></div><div className="reading-note">{note}</div><div className="reading-track"><i style={{width:(percent===null?0:Math.max(0,Math.min(100,percent)))+"%"}}/></div>{onClick&&<span className="reading-hint">Open resource details <ChevronRight size={13}/></span>}</button>;}
function DetailCard({icon,index,title,children}:{icon:ReactNode;index:string;title:string;children:ReactNode}){return <section className="detail-card"><div className="detail-card-head"><span className="detail-card-icon">{icon}</span><span className="section-index">{index}</span><h3>{title}</h3></div><div className="detail-card-body">{children}</div></section>;}
function DetailRow({label,value}:{label:string;value:string}){return <div className="detail-row"><span>{label}</span><b>{value}</b></div>;}
function EmptyInfo({text}:{text:string}){return <div className="empty-info">{text}</div>;}
