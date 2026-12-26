import {useCallback,useEffect,useMemo,useRef,useState} from "react";
import type {ReactNode} from "react";
import {Activity,Cpu,RefreshCw,Search,ShieldCheck,SquareActivity,Monitor,Microchip,Database,Wifi,Thermometer,Layers,MemoryStick} from "lucide-react";
import {Area,AreaChart,CartesianGrid,ResponsiveContainer,Tooltip,XAxis,YAxis} from "recharts";
import {getDashboardData,getProcessList,getSystemDetails} from "../services/system";
import type {DashboardData,ProcessInfo,SystemDetails} from "../types/system";

type Page="overview"|"processes"|"details";
type Point={time:string;cpu:number;memory:number};
const SAMPLE_MS=1000,PROCESS_SAMPLE_MS=2000,HISTORY_LIMIT=60;
const bytes=(n:number)=>{if(!Number.isFinite(n)||n<0)return "—";const u=["B","KB","MB","GB","TB","PB"];let i=0,v=n;while(v>=1024&&i<u.length-1){v/=1024;i++;}return v.toFixed(i?1:0)+" "+u[i];};
const pct=(n:number,total:number)=>total>0?(n/total*100).toFixed(1)+"%":"—";
const metric=(v:DashboardData["snapshot"]["cpu_usage_percent"])=>v.status==="available"?v.value:null;
const clock=(value:number)=>value?new Date(value*1000).toLocaleTimeString([],{hour:"2-digit",minute:"2-digit",second:"2-digit"}):"—";

export default function App(){
 const [page,setPage]=useState<Page>("overview"),[data,setData]=useState<DashboardData|null>(null),[processList,setProcessList]=useState<ProcessInfo[]>([]),[details,setDetails]=useState<SystemDetails|null>(null);
 const [history,setHistory]=useState<Point[]>([]),[query,setQuery]=useState(""),[loading,setLoading]=useState(true),[processLoading,setProcessLoading]=useState(false),[detailsLoading,setDetailsLoading]=useState(false);
 const [error,setError]=useState<string|null>(null),[detailsError,setDetailsError]=useState<string|null>(null),[updated,setUpdated]=useState<Date|null>(null),[cpuReady,setCpuReady]=useState(false);
 const inFlight=useRef(false),hasBaseline=useRef(false);
 const refresh=useCallback(async()=>{
  if(inFlight.current||document.visibilityState!=="visible")return;
  inFlight.current=true;
  try{const next=await getDashboardData(),hadBaseline=hasBaseline.current;setData(next);setUpdated(new Date());setError(null);if(hadBaseline)setCpuReady(true);hasBaseline.current=true;
   const c=metric(next.snapshot.cpu_usage_percent),m=metric(next.snapshot.memory_usage_percent);
   if(hadBaseline&&c!==null&&m!==null)setHistory(old=>[...old,{time:new Date(next.snapshot.observed_at).toLocaleTimeString([],{minute:"2-digit",second:"2-digit"}),cpu:c,memory:m}].slice(-HISTORY_LIMIT));
  }catch(e){setError(e instanceof Error?e.message:"Unable to collect system data.");}
  finally{setLoading(false);inFlight.current=false;}
 },[]);
 const refreshProcessList=useCallback(async()=>{setProcessLoading(true);try{setProcessList(await getProcessList());}catch(e){setError(e instanceof Error?e.message:"Unable to collect process list.");}finally{setProcessLoading(false);}},[]);
 const refreshDetails=useCallback(async()=>{setDetailsLoading(true);setDetailsError(null);try{setDetails(await getSystemDetails());}catch(e){setDetailsError(e instanceof Error?e.message:"Unable to read hardware inventory.");}finally{setDetailsLoading(false);}},[]);
 useEffect(()=>{void refresh();const id=window.setInterval(()=>void refresh(),SAMPLE_MS);const onVisible=()=>{if(document.visibilityState==="visible")void refresh();};document.addEventListener("visibilitychange",onVisible);return()=>{window.clearInterval(id);document.removeEventListener("visibilitychange",onVisible);};},[refresh]);
 useEffect(()=>{if(page==="details"&&!details&&!detailsLoading)void refreshDetails();},[page,details,detailsLoading,refreshDetails]);
 useEffect(()=>{if(page!=="processes")return;void refreshProcessList();const id=window.setInterval(()=>{if(document.visibilityState==="visible")void refreshProcessList();},PROCESS_SAMPLE_MS);return()=>window.clearInterval(id);},[page,refreshProcessList]);
 const processes=useMemo(()=>processList.filter(p=>p.name.toLowerCase().includes(query.toLowerCase())),[processList,query]);
 const snapshot=data?.snapshot,cpu=snapshot&&cpuReady?metric(snapshot.cpu_usage_percent):null,memory=snapshot?metric(snapshot.memory_usage_percent):null;
 const title=page==="overview"?"System overview":page==="processes"?"Process activity":"System details";
 const subtitle=page==="overview"?"A live reading of what your machine is doing.":page==="processes"?"Inspect running workloads and their resource footprint.":"A hardware-level inventory collected directly from Windows.";
 return <main className="orin-shell"><aside className="rail">
  <div className="identity"><div className="identity-mark"><img src="/favicon.png" alt=""/></div><span>ORIN</span></div><div className="rail-rule"/>
  <div className="rail-caption">WORKSPACE</div>
  <button className={"rail-link "+(page==="overview"?"selected":"")} onClick={()=>setPage("overview")}><SquareActivity/><span>Overview</span><i/></button>
  <button className={"rail-link "+(page==="processes"?"selected":"")} onClick={()=>setPage("processes")}><Cpu/><span>Processes</span><i/></button>
  <button className={"rail-link "+(page==="details"?"selected":"")} onClick={()=>setPage("details")}><Layers/><span>Details</span><i/></button>
  <div className="rail-bottom"><div className="rail-caption">VERSION 0.2.0</div><div className="rail-status"><span/> LOCAL SESSION</div></div>
 </aside><section className="workspace">
  <header className="masthead"><div><div className="overline"><span>PERSONAL SYSTEM INTELLIGENCE</span><b> / </b> WINDOWS</div><h1>{title}<span className="title-period">.</span></h1><p className="intro">{subtitle}</p></div>
   <div className="mast-actions"><div className="live-state"><span className="live-dot"/>{error?"COLLECTOR ISSUE":"LIVE"}<small>{updated?updated.toLocaleTimeString():"—"}</small></div><button className="icon-button" onClick={()=>page==="details"?void refreshDetails():page==="processes"?void refreshProcessList():void refresh()} aria-label="Refresh"><RefreshCw size={15}/></button></div>
  </header>
  {error&&page!=="details"&&<div className="notice"><ShieldCheck size={16}/><span>{error}</span></div>}
  <div className="page-stage" key={page}>
   {page==="overview"&&<Overview snapshot={snapshot} cpu={cpu} memory={memory} history={history} loading={loading}/>}
   {page==="processes"&&<Processes processes={processes} count={processList.length} loading={processLoading} query={query} setQuery={setQuery} cpuReady={cpuReady}/>}
   {page==="details"&&<Details data={details} loading={detailsLoading} error={detailsError} onRefresh={()=>void refreshDetails()}/>}
  </div>
  <footer className="page-foot"><span>ORIN / SYSTEM INTELLIGENCE / 0.2.0</span><span>OBSERVE <i>—</i> UNDERSTAND</span></footer>
 </section></main>;
}

function Overview({snapshot,cpu,memory,history,loading}:{snapshot:DashboardData["snapshot"]|undefined;cpu:number|null;memory:number|null;history:Point[];loading:boolean}){
 return <>
  <section className="readings"><Metric label="PROCESSOR" symbol="01" value={cpu===null?"—":cpu.toFixed(1)} unit={cpu===null?"":"%"} note="Total utilization" percent={cpu}/><Metric label="MEMORY" symbol="02" value={memory===null?"—":memory.toFixed(1)} unit={memory===null?"":"%"} note={snapshot?bytes(snapshot.memory_used_bytes)+" USED / "+bytes(snapshot.memory_total_bytes):"Awaiting sample"} percent={memory}/><Metric label="PROCESSES" symbol="03" value={snapshot?String(snapshot.process_count):"—"} unit="" note="Active process entries" percent={null}/><Metric label="STORAGE" symbol="04" value="—" unit="" note="See complete inventory in Details" percent={null}/></section>
  <div className="section-heading"><div><span className="section-index">A / 01</span><h2>Performance trace</h2></div><span className="section-meta">1 SECOND INTERVAL <i/> LAST 60 SAMPLES</span></div>
  <section className="trace-panel"><div className="trace-legend"><span><i className="legend-cpu"/> CPU</span><span><i className="legend-memory"/> MEMORY</span><span className="trace-unit">UTILIZATION / %</span></div>
   <div className="trace-chart">{history.length>1?<ResponsiveContainer width="100%" height="100%"><AreaChart data={history} margin={{top:12,right:8,left:-24,bottom:0}}><defs><linearGradient id="orinCpuFill" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stopColor="#f4f4f4" stopOpacity={.16}/><stop offset="100%" stopColor="#f4f4f4" stopOpacity={0}/></linearGradient><linearGradient id="orinMemoryFill" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stopColor="#888" stopOpacity={.12}/><stop offset="100%" stopColor="#888" stopOpacity={0}/></linearGradient></defs><CartesianGrid stroke="#242424" strokeDasharray="2 6" vertical={false}/><XAxis dataKey="time" hide/><YAxis domain={[0,100]} tick={{fill:"#777",fontSize:10}} axisLine={false} tickLine={false}/><Tooltip contentStyle={{background:"#101010",border:"1px solid #444",borderRadius:2,color:"#fff",fontSize:11}}/><Area type="monotone" dataKey="cpu" name="CPU" stroke="#f4f4f4" strokeWidth={1.7} fill="url(#orinCpuFill)" isAnimationActive={false} dot={false}/><Area type="monotone" dataKey="memory" name="Memory" stroke="#777" strokeWidth={1.5} fill="url(#orinMemoryFill)" isAnimationActive={false} dot={false}/></AreaChart></ResponsiveContainer>:<div className="trace-empty"><Activity size={19}/><b>{loading?"ACQUIRING FIRST SAMPLE":"COLLECTING PERFORMANCE DATA"}</b><span>History builds as measurements arrive.</span></div>}</div>
   <div className="trace-foot"><span>LOCAL · EPHEMERAL HISTORY</span><span>{history.length.toString().padStart(2,"0")} / 60 POINTS</span></div>
  </section>
  <div className="section-heading process-heading"><div><span className="section-index">A / 02</span><h2>System state</h2></div><span className="section-meta">LIVE TELEMETRY</span></div>
  <section className="state-strip"><div><span>COLLECTOR</span><b>{snapshot?"OPERATIONAL":"INITIALIZING"}</b></div><div><span>MEMORY CAPACITY</span><b>{snapshot?bytes(snapshot.memory_total_bytes):"—"}</b></div><div><span>RUNNING PROCESSES</span><b>{snapshot?.process_count??"—"}</b></div><div><span>DATA MODEL</span><b>SCHEMA 1</b></div></section>
 </>;
}
function Processes({processes,count,loading,query,setQuery,cpuReady}:{processes:ProcessInfo[];count:number;loading:boolean;query:string;setQuery:(s:string)=>void;cpuReady:boolean}){
 return <><div className="section-heading page-section-heading"><div><span className="section-index">B / 01</span><h2>Running processes</h2></div><span className="section-meta">LIVE PROCESS SNAPSHOT</span></div><section className="process-panel">
  <div className="process-toolbar"><div><b>PROCESS ACTIVITY</b><span>{count} DETECTED</span></div><label className="process-search"><Search size={14}/><input value={query} onChange={e=>setQuery(e.target.value)} placeholder="Filter processes"/></label></div>
  <div className="process-table-wrap"><table className="process-table"><thead><tr><th>PROCESS</th><th>PID</th><th>CPU</th><th>MEMORY</th><th>START TIME</th></tr></thead><tbody>
   {processes.length?processes.map(p=><tr key={p.pid+"-"+p.started_at_epoch_seconds}><td><span className="process-glyph">{p.name.slice(0,1).toUpperCase()||"?"}</span><b className="process-name">{p.name||"Unknown process"}</b></td><td className="numeric">{p.pid}</td><td className="numeric cpu-number">{cpuReady?p.cpu_usage_percent.toFixed(1):"—"}{cpuReady&&<small>%</small>}</td><td className="numeric">{bytes(p.memory_bytes)}</td><td className="numeric time-number">{clock(p.started_at_epoch_seconds)}</td></tr>):<tr><td colSpan={5} className="table-empty">{loading?"READING PROCESS TABLE":"NO MATCHING PROCESSES"}</td></tr>}
  </tbody></table></div><div className="process-foot"><span>SHOWING {processes.length} OF {count}</span><span>CPU NORMALIZED TO TOTAL LOGICAL PROCESSOR CAPACITY</span></div>
 </section></>;
}
function Details({data,loading,error,onRefresh}:{data:SystemDetails|null;loading:boolean;error:string|null;onRefresh:()=>void}){
 if(loading&&!data)return <div className="details-loading"><div className="loading-mark"/><b>READING HARDWARE INVENTORY</b><span>Querying CPU, memory, storage, network and available sensors.</span></div>;
 if(error&&!data)return <div className="details-error"><b>INVENTORY COLLECTION FAILED</b><span>{error}</span><button onClick={onRefresh}>TRY AGAIN</button></div>;
 if(!data)return null;
 const mem=data.memory,usedDisk=data.disks.reduce((n,d)=>n+(d.total_bytes-d.available_bytes),0),totalDisk=data.disks.reduce((n,d)=>n+d.total_bytes,0);
 return <>
  <div className="details-intro"><div><span className="section-index">C / 01</span><h2>Hardware inventory</h2><p>Collected {new Date(data.collected_at).toLocaleString()} · On-demand snapshot</p></div><button className="outline-action" onClick={onRefresh}><RefreshCw size={13}/> REFRESH INVENTORY</button></div>
  <section className="details-grid">
   <DetailCard icon={<Monitor/>} index="01" title="Operating system"><DetailRow label="Operating system" value={data.os.name}/><DetailRow label="Version" value={data.os.version}/><DetailRow label="Kernel" value={data.os.kernel}/><DetailRow label="Computer name" value={data.os.host_name}/><DetailRow label="Architecture" value={data.os.architecture}/></DetailCard>
   <DetailCard icon={<Microchip/>} index="02" title="Processor"><DetailRow label="Model" value={data.cpu.brand}/><DetailRow label="Vendor" value={data.cpu.vendor_id}/><DetailRow label="Logical processors" value={String(data.cpu.logical_processors)}/><DetailRow label="Physical cores" value={data.cpu.physical_cores===null?"Unavailable":String(data.cpu.physical_cores)}/><DetailRow label="Reported frequency" value={data.cpu.frequency_mhz?data.cpu.frequency_mhz.toLocaleString()+" MHz":"Unavailable"}/><DetailRow label="Current usage" value={data.cpu.usage_percent.toFixed(1)+"%"}/><div className="core-list"><div className="core-list-title">LOGICAL PROCESSOR ACTIVITY</div>{data.cpu.cores.map((core,i)=><div className="core-row" key={core.name+i}><span>{core.name||("CPU "+(i+1))}</span><div className="core-track"><i style={{width:Math.max(0,Math.min(100,core.usage_percent))+"%"}}/></div><b>{core.usage_percent.toFixed(1)}%</b></div>)}</div></DetailCard>
   <DetailCard icon={<MemoryStick/>} index="03" title="Memory"><DetailRow label="Installed / visible RAM" value={bytes(mem.total_bytes)}/><DetailRow label="In use" value={bytes(mem.used_bytes)}/><DetailRow label="Available" value={bytes(mem.available_bytes)}/><DetailRow label="Utilization" value={pct(mem.used_bytes,mem.total_bytes)}/><DetailRow label="Swap total" value={bytes(mem.swap_total_bytes)}/><DetailRow label="Swap used" value={bytes(mem.swap_used_bytes)}/><div className="capacity-track"><i style={{width:pct(mem.used_bytes,mem.total_bytes)}}/></div></DetailCard>
   <DetailCard icon={<Database/>} index="04" title="Storage devices">{data.disks.length?data.disks.map((d,i)=><div className="inventory-item" key={d.mount_point+i}><div><b>{d.name||"Disk"}</b><small>{d.mount_point+" · "+d.file_system+(d.removable?" · REMOVABLE":"")}</small></div><strong>{bytes(d.total_bytes-d.available_bytes)} <small>/ {bytes(d.total_bytes)}</small></strong><div className="capacity-track"><i style={{width:pct(d.total_bytes-d.available_bytes,d.total_bytes)}}/></div><small>{bytes(d.available_bytes)} available</small></div>):<EmptyInfo text="No storage devices were returned by the system API."/>}{data.disks.length>0&&<DetailRow label="Total capacity" value={bytes(totalDisk)}/>}{data.disks.length>0&&<DetailRow label="Total occupied" value={bytes(usedDisk)}/>}</DetailCard>
   <DetailCard icon={<Wifi/>} index="05" title="Network interfaces">{data.networks.length?data.networks.map(n=><div className="inventory-item" key={n.name}><div><b>{n.name}</b><small>{"RX "+bytes(n.received_bytes)+" · TX "+bytes(n.transmitted_bytes)}</small></div><small>ALL-TIME COUNTERS</small><DetailRow label="Received total" value={bytes(n.total_received_bytes)}/><DetailRow label="Sent total" value={bytes(n.total_transmitted_bytes)}/></div>):<EmptyInfo text="No network interfaces were returned."/>}</DetailCard>
   <DetailCard icon={<Thermometer/>} index="06" title="Thermal sensors">{data.sensors.length?data.sensors.map((s,i)=><DetailRow key={s.label+i} label={s.label||"Sensor"} value={(s.temperature_celsius===null?"Unavailable":s.temperature_celsius.toFixed(1)+" °C")+(s.max_temperature_celsius===null?"":" / max "+s.max_temperature_celsius.toFixed(1)+" °C")}/>):<EmptyInfo text="No temperature sensors are exposed to this application on this system. This does not mean the hardware has no sensors."/>}</DetailCard>
  </section>
  <div className="details-disclaimer">DATA SOURCE: WINDOWS SYSTEM INTERFACES VIA RUST / SYSINFO. VALUES DEPEND ON WHAT THE OS AND HARDWARE EXPOSE; UNAVAILABLE FIELDS ARE NOT ESTIMATED.</div>
 </>;
}
function Metric({label,symbol,value,unit,note,percent}:{label:string;symbol:string;value:string;unit:string;note:string;percent:number|null}){return <article className="reading"><div className="reading-head"><span>{symbol}</span><b>{label}</b></div><div className="reading-value">{value}<small>{unit}</small></div><div className="reading-note">{note}</div><div className="reading-track"><i style={{width:(percent===null?0:Math.max(0,Math.min(100,percent)))+"%"}}/></div></article>;}
function DetailCard({icon,index,title,children}:{icon:ReactNode;index:string;title:string;children:ReactNode}){return <section className="detail-card"><div className="detail-card-head"><span className="detail-card-icon">{icon}</span><span className="section-index">{index}</span><h3>{title}</h3></div><div className="detail-card-body">{children}</div></section>;}
function DetailRow({label,value}:{label:string;value:string}){return <div className="detail-row"><span>{label}</span><b>{value}</b></div>;}
function EmptyInfo({text}:{text:string}){return <div className="empty-info">{text}</div>;}
