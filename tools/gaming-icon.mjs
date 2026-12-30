// Draws plugins/gaming-desktop/app.ico: a controller on a dark tile. node tools/gaming-icon.mjs <out.ico> [preview.png]
import fs from 'fs';import zlib from 'zlib';
const mix=(a,b,t)=>a.map((v,i)=>v+(b[i]-v)*t);
const box=(x,y,cx,cy,hw,hh,r)=>{const dx=Math.abs(x-cx)-hw+r,dy=Math.abs(y-cy)-hh+r;return Math.hypot(Math.max(dx,0),Math.max(dy,0))+Math.min(Math.max(dx,dy),0)-r};
const rod=(x,y,ax,ay,bx,by,ra,rb)=>{const vx=bx-ax,vy=by-ay,t=Math.min(1,Math.max(0,((x-ax)*vx+(y-ay)*vy)/(vx*vx+vy*vy)));return Math.hypot(x-ax-vx*t,y-ay-vy*t)-(ra+(rb-ra)*t)};
const soft=(a,b,k)=>{const h=Math.max(k-Math.abs(a-b),0)/k;return Math.min(a,b)-h*h*k/4};
// all in a square of 0..1; small sizes get a larger controller and thicker signs
function at(x,y,small){
  const tile=box(x,y,.5,.5,.47,.47,.2); if(tile>0) return [0,0,0,0];
  let c=mix([44,54,68],[20,25,33],y); if(tile>-.018&&!small) c=mix(c,[255,255,255],.2);
  const k=small?1.16:1, u=(x-.5)/k+.5, v=(y-.5)/k+.5, m=Math.abs(u-.5)+.5;
  const pad=soft(box(u,v,.5,.455,.27,.135,.13),rod(m,v,.70,.47,.775,.645,.125,.075),.06);
  if(pad<0){
    c=mix([255,255,255],[214,222,232],Math.min(1,Math.max(0,(v-.3)/.45)));
    const t=small?.034:.026,l=small?.082:.072;
    if(Math.min(box(u,v,.355,.455,l,t,.008),box(u,v,.355,.455,t,l,.008))<0) c=[30,37,47];
    const r=small?.046:.037;
    if(Math.hypot(u-.605,v-.49)<r||Math.hypot(u-.69,v-.42)<r) c=[34,184,96];
  }
  return [...c,255];
}
function png(n){
  const s=n<64?16:6,raw=Buffer.alloc(n*(n*4+1));
  for(let j=0;j<n;j++)for(let i=0;i<n;i++){let a=0,c=[0,0,0];
    for(let q=0;q<s*s;q++){const p=at((i+(q%s+.5)/s)/n,(j+(Math.floor(q/s)+.5)/s)/n,n<=32);if(p[3]){a++;for(let e=0;e<3;e++)c[e]+=p[e]}}
    const o=j*(n*4+1)+1+i*4;if(a){for(let e=0;e<3;e++)raw[o+e]=Math.round(c[e]/a);raw[o+3]=Math.round(255*a/(s*s))}}
  const part=(t,d)=>{const b=Buffer.concat([Buffer.from(t),d]),l=Buffer.alloc(4),e=Buffer.alloc(4);l.writeUInt32BE(d.length);e.writeUInt32BE(zlib.crc32(b));return Buffer.concat([l,b,e])};
  const h=Buffer.alloc(13);h.writeUInt32BE(n,0);h.writeUInt32BE(n,4);h[8]=8;h[9]=6;
  return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),part('IHDR',h),part('IDAT',zlib.deflateSync(raw,{level:9})),part('IEND',Buffer.alloc(0))]);
}
const sizes=[16,20,24,32,40,48,64,128,256],all=sizes.map(png),head=Buffer.alloc(6+16*sizes.length);
head.writeUInt16LE(1,2);head.writeUInt16LE(sizes.length,4);let p=head.length;
sizes.forEach((n,i)=>{const o=6+16*i;head[o]=head[o+1]=n&255;head.writeUInt16LE(1,o+4);head.writeUInt16LE(32,o+6);head.writeUInt32LE(all[i].length,o+8);head.writeUInt32LE(p,o+12);p+=all[i].length});
fs.writeFileSync(process.argv[2],Buffer.concat([head,...all]));
if(process.argv[3]) fs.writeFileSync(process.argv[3],all.at(-1));
