import {useCallback,useEffect,useMemo,useRef,useState} from "react";
import {Activity,Cpu,RefreshCw,Search,ShieldCheck,SquareActivity} from "lucide-react";
import {Area,AreaChart,CartesianGrid,ResponsiveContainer,Tooltip,XAxis,YAxis} from "recharts";
import {getDashboardData} from "../services/system";
import type {DashboardData,ProcessInfo} from "../types/system";

type Point={time:string;cpu:number;memory:number};
const SAMPLE_MS=1000;
const HISTORY_LIMIT=60;
const bytes=(n:number)=>{if(!Number.isFinite(n)||n<0)return "—";const units=["B","KB","MB","GB","TB"];let i=0,v=n;while(v>=1024&&i<units.length-1){v/=1024;i++;}return `${v.toFixed(i?1:0)} ${units[i]}`;};
const metric=(value:DashboardData["snapshot"]["cpu_usage_percent"])=>value.status==="available"?value.value:null;
const clock=(value:number)=>value?new Date(value*1000).toLocaleTimeString([],{hour:"2-digit",minute:"2-digit",second:"2-digit"}):"—";

export default function App(){
 const [data,setData]=useState<DashboardData|null>(null);
 const [history,setHistory]=useState<Point[]>([]);
 const [query,setQuery]=useState("");
 const [loading,setLoading]=useState(true);
 const [error,setError]=useState<string|null>(null);
 const [updated,setUpdated]=useState<Date|null>(null);
 const [cpuReady,setCpuReady]=useState(false);
 const inFlight=useRef(false);
 const hasBaseline=useRef(false);

 const refresh=useCallback(async()=>{
  if(inFlight.current||document.visibilityState!=="visible")return;
  inFlight.current=true;
  try{
   const next=await getDashboardData();
   const hadBaseline=hasBaseline.current;
   setData(next);setUpdated(new Date());setError(null);
   if(hadBaseline)setCpuReady(true);
   hasBaseline.current=true;
   const cpu=metric(next.snapshot.cpu_usage_percent),memory=metric(next.snapshot.memory_usage_percent);
   if(hadBaseline&&cpu!==null&&memory!==null)setHistory(old=>[...old,{time:new Date(next.snapshot.observed_at).toLocaleTimeString([],{minute:"2-digit",second:"2-digit"}),cpu,memory}].slice(-HISTORY_LIMIT));
  }catch(e){setError(e instanceof Error?e.message:"Unable to collect system data.");}
  finally{setLoading(false);inFlight.current=false;}
 },[]);

 useEffect(()=>{
  void refresh();
  const id=window.setInterval(()=>void refresh(),SAMPLE_MS);
  const onVisible=()=>{if(document.visibilityState==="visible")void refresh();};
  document.addEventListener("visibilitychange",onVisible);
  return()=>{window.clearInterval(id);document.removeEventListener("visibilitychange",onVisible);};
 },[refresh]);

 const processes=useMemo(()=>data?.processes.filter(p=>p.name.toLowerCase().includes(query.toLowerCase()))??[],[data,query]);
 const snapshot=data?.snapshot;
 const cpu=snapshot&&cpuReady?metric(snapshot.cpu_usage_percent):null;
 const memory=snapshot?metric(snapshot.memory_usage_percent):null;

 return <main className="orin-shell">
  <aside className="rail">
   <div className="identity"><div className="identity-mark"><img src="/favicon.png" alt=""/></div><span>ORIN</span></div>
   <div className="rail-rule"/>
   <div className="rail-caption">SPACE</div>
   <a className="rail-link selected" href="#overview"><SquareActivity/><span>Overview</span><i/></a>
   <a className="rail-link" href="#processes"><Cpu/><span>Processes</span></a>
   <div className="rail-bottom"><div className="rail-caption">BUILD 0.1.0</div><div className="rail-status"><span/> LOCAL SESSION</div></div>
  </aside>

  <section className="workspace" id="overview">
   <header className="masthead">
    <div><div className="overline"><span>PERSONAL SYSTEM INTELLIGENCE</span><b> / </b> WINDOWS</div><h1>System overview<span className="title-period">.</span></h1><p className="intro">A live reading of what your machine is doing.</p></div>
    <div className="mast-actions"><div className="live-state"><span className="live-dot"/>{error?"COLLECTOR ISSUE":"LIVE"}<small>{updated?updated.toLocaleTimeString():"—"}</small></div><button className="icon-button" onClick={()=>void refresh()} aria-label="Refresh data"><RefreshCw size={15}/></button></div>
   </header>

   {error&&<div className="notice"><ShieldCheck size={16}/><span>{error}</span></div>}

   <section className="readings" aria-label="Live system readings">
    <Metric label="PROCESSOR" symbol="01" value={cpu===null?"—":cpu.toFixed(1)} unit={cpu===null?"":"%"} note="Total utilization" percent={cpu}/>
    <Metric label="MEMORY" symbol="02" value={memory===null?"—":memory.toFixed(1)} unit={memory===null?"":"%"} note={snapshot?`${bytes(snapshot.memory_used_bytes)} USED / ${bytes(snapshot.memory_total_bytes)}`:"Awaiting sample"} percent={memory}/>
    <Metric label="PROCESSES" symbol="03" value={snapshot?String(snapshot.process_count):"—"} unit="" note="Active process entries" percent={null}/>
    <Metric label="STORAGE" symbol="04" value="—" unit="" note="Not collected in this build" percent={null}/>
   </section>

   <div className="section-heading"><div><span className="section-index">A / 01</span><h2>Performance trace</h2></div><span className="section-meta">1 SECOND INTERVAL <i/> LAST 60 SAMPLES</span></div>
   <section className="trace-panel">
    <div className="trace-legend"><span><i className="legend-cpu"/> CPU</span><span><i className="legend-memory"/> MEMORY</span><span className="trace-unit">UTILIZATION / %</span></div>
    <div className="trace-chart">{history.length>1?<ResponsiveContainer width="100%" height="100%"><AreaChart data={history} margin={{top:12,right:8,left:-24,bottom:0}}><defs><linearGradient id="orinCpuFill" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stopColor="#f4f4f4" stopOpacity={.16}/><stop offset="100%" stopColor="#f4f4f4" stopOpacity={0}/></linearGradient><linearGradient id="orinMemoryFill" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stopColor="#888" stopOpacity={.12}/><stop offset="100%" stopColor="#888" stopOpacity={0}/></linearGradient></defs><CartesianGrid stroke="#242424" strokeDasharray="2 6" vertical={false}/><XAxis dataKey="time" tick={{fill:"#777",fontSize:10}} axisLine={false} tickLine={false}/><YAxis domain={[0,100]} tick={{fill:"#777",fontSize:10}} axisLine={false} tickLine={false}/><Tooltip contentStyle={{background:"#101010",border:"1px solid #444",borderRadius:2,color:"#fff",fontSize:11}}/><Area type="monotone" dataKey="cpu" name="CPU" stroke="#f4f4f4" strokeWidth={1.7} fill="url(#orinCpuFill)" isAnimationActive={false} dot={false}/><Area type="monotone" dataKey="memory" name="Memory" stroke="#777" strokeWidth={1.5} fill="url(#orinMemoryFill)" isAnimationActive={false} dot={false}/></AreaChart></ResponsiveContainer>:<div className="trace-empty"><Activity size={19}/><b>{loading?"ACQUIRING FIRST SAMPLE":"COLLECTING PERFORMANCE DATA"}</b><span>History builds as measurements arrive.</span></div>}</div>
    <div className="trace-foot"><span>LOCAL · EPHEMERAL HISTORY</span><span>{history.length.toString().padStart(2,"0")} / {HISTORY_LIMIT} POINTS</span></div>
   </section>

   <div className="section-heading process-heading" id="processes"><div><span className="section-index">A / 02</span><h2>Top processes</h2></div><span className="section-meta">RANKED BY CPU LOAD</span></div>
   <section className="process-panel">
    <div className="process-toolbar"><div><b>PROCESS ACTIVITY</b><span>{snapshot? `${snapshot.process_count} DETECTED`:"WAITING FOR DATA"}</span></div><label className="process-search"><Search size={14}/><input value={query} onChange={e=>setQuery(e.target.value)} placeholder="Filter processes"/></label></div>
    <div className="process-table-wrap"><table className="process-table"><thead><tr><th>PROCESS</th><th>PID</th><th>CPU</th><th>MEMORY</th><th>START TIME</th></tr></thead><tbody>
     {processes.length?processes.map((p:ProcessInfo)=><tr key={`${p.pid}-${p.started_at_epoch_seconds}`}><td><span className="process-glyph">{p.name.slice(0,1).toUpperCase()||"?"}</span><b className="process-name">{p.name||"Unknown process"}</b></td><td className="numeric">{p.pid}</td><td className="numeric cpu-number">{cpuReady?p.cpu_usage_percent.toFixed(1):"—"}{cpuReady&&<small>%</small>}</td><td className="numeric">{bytes(p.memory_bytes)}</td><td className="numeric time-number">{clock(p.started_at_epoch_seconds)}</td></tr>):<tr><td colSpan={5} className="table-empty">{loading?"READING PROCESS TABLE":"NO MATCHING PROCESSES"}</td></tr>}
    </tbody></table></div>
    <div className="process-foot"><span>SHOWING {processes.length} OF {snapshot?.process_count??0}</span><span>CPU NORMALIZED TO TOTAL LOGICAL PROCESSOR CAPACITY</span></div>
   </section>
   <footer className="page-foot"><span>ORIN / SYSTEM INTELLIGENCE</span><span>OBSERVE <i>—</i> UNDERSTAND</span></footer>
  </section>
 </main>;
}

function Metric({label,symbol,value,unit,note,percent}:{label:string;symbol:string;value:string;unit:string;note:string;percent:number|null}){
 return <article className="reading"><div className="reading-head"><span>{symbol}</span><b>{label}</b></div><div className="reading-value">{value}<small>{unit}</small></div><div className="reading-note">{note}</div><div className="reading-track"><i style={{width:`${percent===null?0:Math.max(0,Math.min(100,percent))}%`}}/></div></article>;
}