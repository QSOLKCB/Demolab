// SPDX-License-Identifier: Apache-2.0
// The same gates, steering samples and 60 Hz clock as examples/relay_run.rs.
const course=__COURSE__;
const gateTick=i=>course.first+i*course.interval;
function driveTick(tick,state,desired,emit){
  const play=(slot,asset,gain,pan=0)=>emit({op:'play',slot,asset,gain,pan});
  if(tick===0){
    play(0,'motor',48);play(1,'score',46);play(2,'ready',85);
  }
  if(tick<course.finish&&desired!==state.lane){
    state.lane=desired;
    emit({op:'set',slot:0,gain:48,pan:desired*65});
  }
  course.gates.forEach((gate,i)=>{
    if(tick!==gateTick(i))return;
    const hit=state.lane===gate;
    if(hit)state.cells++;
    state.flash=hit?1:-1;state.when=tick;
    play(3,hit?'cell':'crash',72,state.lane*50);
  });
  if(tick===course.finish){emit({op:'stop_all'});play(2,'finish',88);}
}
function pilot(tick,lane){
  const i=course.demo.findIndex((_,i)=>tick+course.lead===gateTick(i));
  return i<0?lane:course.demo[i];
}
function demoLog(hash){
  const events=[],state={lane:0,cells:0};
  for(let t=0;t<course.ticks;t++)
    driveTick(t,state,pilot(t,state.lane),command=>events.push({frame:t*800,command}));
  return {format:'demolab.events.v1',bank_sha256:hash,frames:course.ticks*800,events};
}

// Project the road, illuminated edge rails, lane markers and obstacles into
// camera space. The overhead view uses the same world and collision times.
function drawRoad(tick,state,top){
  const c=$('race').getContext('2d'),W=900,H=454;
  const fill=(color,x,y,w,h)=>{c.fillStyle=color;c.fillRect(x,y,w,h)};
  const poly=(color,...vs)=>{
    c.fillStyle=color;c.beginPath();
    for(const v of vs)c.lineTo(...v);
    c.closePath();c.fill();
  };
  const backdrop=c.createLinearGradient(0,0,0,198);
  for(const [p,color] of [[0,'#070d1c'],[.44,'#2b2357'],[.76,'#a04469'],[1,'#fd925a']])backdrop.addColorStop(p,color);
  fill(top?'#0c1422':backdrop,0,0,W,H);
  if(!top){
    for(let i=1;i<150;i++)fill('#cccfff88',(i*197)%W,(i*i*19)%129,1.5,1.5);
    const sun=c.createLinearGradient(0,51,0,182);
    sun.addColorStop(0,'#ffe796');sun.addColorStop(1,'#ff5079');
    c.save();c.shadowColor='#ff7951';c.shadowBlur=42;
    c.beginPath();c.arc(450,120,67,0,Math.PI*2);c.fillStyle=sun;c.fill();c.clip();
    c.shadowBlur=0;
    for(let i=0;i<12;i++)fill('#ab466a',380,102+i*7,140,1+i*.32);
    c.restore();
    for(let layer=0;layer<3;layer++){
      for(let i=0;i<42;i++){
        const x=i*23-layer*16;
        const b=1+Math.abs(x-450)/150;
        const height=12+((i*i*17+layer*43)%39)*b*(.5+layer*.25);
        const tone=['#452b54','#241e3f','#11182d'][layer];
        fill(tone,x,188-height,27,200);
        if(i%3===0)fill(tone,x+16,172-height,2,26);
        fill('#7391d025',x,188-height,3,height);
        for(let j=0;j<height/7;j++){
          if((i+j*7)%4===0)fill(i%3?'#5ad4c481':'#fb968aab',x+6,194-height+j*7,3+i%10,2);
        }
      }
    }
    fill('#0a1421',0,186,W,H-186);
  }
  const world=(x,z,y=0)=>{
    if(top)return [450+x*138,375-z*2.8-y*2];
    const scale=25/(25+z);
    return [450+x*180*scale,176+(189-y*154)*scale];
  };
  const tile=(colour,x0,x1,z0,z1,h=0)=>poly(colour,world(x0,z0,h),world(x1,z0,h),world(x1,z1,h),world(x0,z1,h));
  const near=top?-30:-9,far=top?145:480;
  if(!top){
    for(let i=0;i<50;i++)tile('#20334e',-11,11,i*8-tick%8,i*8+.13-tick%8);
    for(let i=-20;i<=20;i++)tile('#20334e',i,i+.015,near,far);
  }
  tile('#1d253b',-1.62,1.62,near,far);
  tile('#202a42',-.5,.5,near,far);
  for(let i=0;i<=60;i++){
    const z=i*8-tick%8;
    if(z<near||z>far)continue;
    tile('#2a3550',-1.6,1.6,z,z+.12);
    for(const side of [-1,1]){
      tile('#98a7c5',side*.49,side*.51,z,z+4.3);
      tile('#5fe5cd',side*1.55,side*1.62,z,z+3.9);
    }
  }
  for(const side of [-1,1]){
    tile('#78f6dc',side*1.48,side*1.5,near,far);
    tile('#685fa9',side*1.66,side*1.73,near,far,.09);
    tile('#c7bafa',side*1.66,side*1.68,near,far,.12);
  }
  for(let i=27;i>=0;i--){
    const z=i*18-(tick%18);
    if(z<near||z>far)continue;
    for(const side of [-1,1]){
      const [x,y]=world(side*1.86,z);
      const k=top ? .5 : 25/(25+z);
      const h=top?24:154*k;
      fill('#424568',x-4*k,y-h,8*k,h);
      fill('#85ffe7',x-2*k,y-h,4*k,h*.82);
      if(!top){
        poly('#5c729a',[x-4*k,y-h],[x-side*36*k,y-h-28*k],[x-side*38*k,y-h-22*k],[x+3*k,y-h+7*k]);
        fill('#d5fffc',x-(side===1?71: -33)*k,y-h-29*k,38*k,7*k);
      }
    }
  }
  for(let i=course.gates.length-1;i>=0;i--){
    const z=gateTick(i)-tick;
    if(z<near||z>far)continue;
    for(const l of [-1,0,1]){
      const [x,y]=world(l,z);
      const f=top ? .8 : 25/(25+z);
      c.save();c.translate(x,y);c.scale(f,f);
      if(l===course.gates[i]){
        c.shadowBlur=15*f;c.shadowColor='#a3ff95';
        poly('#9affb9',[0,-88],[31,-52],[0,-14],[-31,-52]);
        poly('#174b47',[0,-78],[22,-52],[0,-24],[-22,-52]);
        poly('#deff8e',[0,-66],[11,-52],[0,-38],[-11,-52]);
      }else{
        poly('#813737',[-62,0],[-51,-56],[51,-56],[62,0]);
        fill('#ff906b',-54,-55,108,7);fill('#ff906b',-61,-8,122,7);
        for(let j=-2;j<=2;j++)poly('#ffae72',[j*18-10,-13],[j*18+3,-13],[j*18+14,-44],[j*18+1,-44]);
      }
      c.restore();
    }
  }
  const [x,y]=world(state.lane,0);
  c.save();c.translate(x,y);if(top)c.scale(.78,.92);
  fill('#070d19',-67,-22,134,37);
  poly('#6358a1',[-75,2],[-65,-35],[-34,-62],[34,-62],[65,-35],[75,2]);
  poly('#bcaeff',[-65,-35],[-35,-62],[35,-62],[65,-35]);
  poly('#15283b',[-44,-35],[-27,-56],[27,-56],[44,-35]);
  poly('#72d4ce',[-41,-36],[-31,-47],[32,-47],[40,-36]);
  fill('#252135',-64,-25,128,24);
  for(const d of [-1,1]){
    fill('#11162b',d*55-14,-7,28,22);
    c.shadowColor='#ff606d';c.shadowBlur=15;
    fill('#ff596b',d*40-19,-20,38,8);fill('#ffcec1',d*40-18,-18,36,2);
    c.shadowBlur=0;
  }
  fill('#7fe7cd',-13,-15,26,5);c.restore();
  if(tick-state.when<10)fill(state.flash>0?'#91ffd329':'#ff5a513d',0,0,W,H);
  $('cellScore').textContent=String(state.cells).padStart(2,'0')+' / 12 cells';
}
