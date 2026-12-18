const fs=require('fs'),path=require('path');const {Resvg}=require('@resvg/resvg-js');
const L=n=>fs.readFileSync(`node_modules/lucide-static/icons/${n}.svg`,'utf8').replace(/^[\s\S]*?<svg[^>]*>/,'').replace(/<\/svg>\s*$/,'');
const TOOL='#4FC3F7',OSD='#FFB74D',FLOW='#BA68C8',AUD='#66BB6A';
function render(inner,color,size,face){
  const stroke=color, sw=2.4, pad=face?44:36, scale=(256-pad*2)/24;
  const bg=`<rect width="256" height="256" rx="${face?0:44}" fill="#000"/>`;
  const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256">${bg}<g transform="translate(${pad},${pad}) scale(${scale})" fill="none" stroke="${stroke}" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round">${inner}</g></svg>`;
  return new Resvg(svg,{fitTo:{mode:'width',value:size}}).render().asPng();
}
const A='../OpenStreamDock/plugins/com.amansprojects.starterpack.sdPlugin/assets/icons/',S='../OpenStreamDock/static/';
// [lucide icon, accent, list file(s), face file(s)]
const M=[
 ['keyboard',TOOL,['sd_hotkey'],['btn_sd_hotkey']],
 ['command',TOOL,['sd_super'],['btn_sd_super']],
 ['toggle-left',TOOL,['sd_hotkeyswitch'],['btn_sd_hotkeyswitch']],
 ['type',TOOL,['sd_text'],['btn_sd_text']],
 ['key-round',TOOL,['sd_password'],['btn_sd_password']],
 ['globe',TOOL,['sd_website'],['btn_sd_website']],
 ['folder-open',TOOL,['sd_open'],['btn_sd_open']],
 ['layout-grid',TOOL,['sd_openapps'],['btn_sd_openapps']],
 ['circle-x',TOOL,['sd_close'],['btn_sd_close']],
 ['mouse-pointer-2',TOOL,['sd_mouse'],['btn_sd_mouse']],
 ['circle-play',AUD,['sd_playaudio'],['btn_sd_playaudio']],
 ['volume-2',AUD,[],['btn_sd_playing']],
 ['square',AUD,['sd_stopaudio'],['btn_sd_stopaudio']],
 ['timer',FLOW,['sd_delay'],['btn_sd_delay']],
 ['terminal',OSD,['runCommand'],['btn_runCommand']],
 ['globe',OSD,['openUrl'],['btn_openUrl']],
 ['keyboard',OSD,['inputSimulation'],['btn_inputSimulation']],
 ['repeat',OSD,['switchProfile'],['btn_switchProfile']],
 ['sun',OSD,['deviceBrightness'],[]],
 ['volume-2',TOOL,['systemVolume'],[]],
 ['skip-forward',TOOL,['multimedia'],[]],
];
for(const [ic,col,list,face] of M){const inner=L(ic);
  for(const f of list) fs.writeFileSync(A+f+'.png',render(inner,'#FFFFFF',128,false));
  for(const f of face) fs.writeFileSync(A+f+'.png',render(inner,col,256,true));}
// static icons (Stream Dock group + operation flow)
const T=[
 ['layers',OSD,['streamdock/switchProfile'],['streamdock/btn_switchProfile']],
 ['chevron-left',OSD,['streamdock/previousPage'],['streamdock/btn_previousPage']],
 ['chevron-right',OSD,['streamdock/nextPage'],['streamdock/btn_nextPage']],
 ['arrow-left-right',OSD,['streamdock/changePage'],[]],
 ['workflow',FLOW,['multi-action'],[]],
 ['toggle-left',FLOW,['toggle-action'],[]],
];
for(const [ic,col,list,face] of T){const inner=L(ic);
  for(const f of list) fs.writeFileSync(S+f+'.png',render(inner,'#FFFFFF',128,false));
  for(const f of face) fs.writeFileSync(S+f+'.png',render(inner,col,256,true));}
console.log('done');
