import{b as Us}from"./chunk-OGFVWCIH.js";import{a as Is,b as Bs,e as Os}from"./chunk-IRMC743B.js";import{$a as Es,A as ss,Aa as vs,B as is,Ba as Mt,C as ns,Ca as ws,Da as Ts,E as G,Ea as Cs,F as he,G as re,Ga as or,H as mt,Ha as Ss,I as as,Ia as Ds,J as cs,Ja as Ps,K as ls,L as hs,M as us,N as ds,Na as Ms,O as ms,Oa as st,Va as Rs,Wa as As,Xa as Fs,Y as fs,Z as It,_ as Bt,_a as Ls,a as $o,ab as Ur,b as Zo,ba as rr,bb as ks,c as Jo,ca as Pe,d as Jt,db as sr,e as ze,ea as Or,eb as Vs,f as er,fa as Vr,g as _e,h as Er,ha as ps,i as H,j as Y,k as He,ka as gs,l as es,m as te,n as ts,o as qe,p as rs,q as W,qa as Ke,r as kr,ra as We,ta as Ie,ua as _s,va as Be,wa as xs,x as tr,xa as ys,z as os,za as bs}from"./chunk-V7GFN4T4.js";import{d as Lo,g as Eo}from"./chunk-7LE2UCPO.js";import{e as Xo,f as Qt}from"./chunk-K2WRZXG3.js";import{a as Zt}from"./chunk-OWYIAMQ3.js";import{a as No,b as qt}from"./chunk-HDLRHFKP.js";import{a as Oo,b as Gt,c as zt,d as Go,e as Ht}from"./chunk-CPNFRVTI.js";import{a as ko,b as pe,f as Nt}from"./chunk-BQR4HUIC.js";import"./chunk-ASWCNHML.js";import{b as Ne,c as Wo,n as Qo}from"./chunk-UCOUIP2Z.js";import{a as zo,j as Xt,p as Ko,q as jo,r as Lr,s as Yo,w as dt}from"./chunk-CYUNBYWR.js";import"./chunk-CN4AE5E7.js";import"./chunk-TMRHNRD3.js";import"./chunk-D54TM2C4.js";import"./chunk-CBINZJWX.js";import"./chunk-2HENXSLV.js";import"./chunk-TWX5D7CF.js";import{A as lt,F as Ho,H as qo,J as Z,L as ht,U as ut,V as De,a as fe,b as ot,e as ve,f as Dt,g as j,i as ge,l as $,q as Pt,r as Vo,s as Uo,t as oe,u as Kt,v as Wt,w as $t,x as jt,y as Yt}from"./chunk-KJG2OYBJ.js";import"./chunk-Y6SLVHK3.js";var Gs={aVertex:(e,t,r,o,s)=>{let i=0,n=0,a=0,c=0;for(let l=0;l<e.length;++l){let u=e[l],h=u.texture,d=u.scaleX,m=u.scaleY,f=u.anchorX,p=u.anchorY,g=h.trim,_=h.orig;g?(n=g.x-f*_.width,i=n+g.width,c=g.y-p*_.height,a=c+g.height):(i=_.width*(1-f),n=_.width*-f,a=_.height*(1-p),c=_.height*-p),t[o]=n*d,t[o+1]=c*m,t[o+s]=i*d,t[o+s+1]=c*m,t[o+s*2]=i*d,t[o+s*2+1]=a*m,t[o+s*3]=n*d,t[o+s*3+1]=a*m,o+=s*4}},aPosition:(e,t,r,o,s)=>{for(let i=0;i<e.length;++i){let n=e[i],a=n.x,c=n.y;t[o]=a,t[o+1]=c,t[o+s]=a,t[o+s+1]=c,t[o+s*2]=a,t[o+s*2+1]=c,t[o+s*3]=a,t[o+s*3+1]=c,o+=s*4}},aRotation:(e,t,r,o,s)=>{for(let i=0;i<e.length;++i){let n=e[i].rotation;t[o]=n,t[o+s]=n,t[o+s*2]=n,t[o+s*3]=n,o+=s*4}},aUV:(e,t,r,o,s)=>{for(let i=0;i<e.length;++i){let n=e[i].texture.uvs;t[o]=n.x0,t[o+1]=n.y0,t[o+s]=n.x1,t[o+s+1]=n.y1,t[o+s*2]=n.x2,t[o+s*2+1]=n.y2,t[o+s*3]=n.x3,t[o+s*3+1]=n.y3,o+=s*4}},aColor:(e,t,r,o,s)=>{for(let i=0;i<e.length;++i){let n=e[i].color;r[o]=n,r[o+s]=n,r[o+s*2]=n,r[o+s*3]=n,o+=s*4}}};function zs(e){let t=Object.values(e),r=t.filter(s=>s.dynamic),o=t.filter(s=>!s.dynamic);return{dynamicUpdate:Ns(r),staticUpdate:Ns(o)}}function Ns(e){let t=0,r=[];for(let o=0;o<e.length;o++){let s=e[o],i=Uo(s.format).stride/4;t+=i,r.push({stride:i,updateFunction:s.updateFunction||Gs[s.attributeName]})}return(o,s,i)=>{let n=0;for(let a=0;a<r.length;a++){let c=r[a];c.updateFunction(o,s,i,n,t),n+=c.stride}}}function qs(){return Tc}function Tc(e,t,r){let o=e.shader._getProgramData(t.glProgram);for(let s in t.groups){let i=t.groups[s],n=i.resources,a=i.layout;if(a)for(let c in a)Hs(e,t,o,r,n[a[c]],c);else{let c=t._uniformBindMap[s];for(let l in n)Hs(e,t,o,r,n[l],c?.[l])}}}function Hs(e,t,r,o,s,i){if(!s)return;let n=e.shader;if(s instanceof ge&&!s.ubo)n.updateUniformGroup(s);else if(s instanceof ge||s instanceof Nt)t.glProgram._uniformBlockData[i]&&n.bindUniformBlock(s,i);else if(s instanceof Vo||s instanceof zt){e.texture.bind(s,o.textureCount);let a=r.uniformData[i];a&&(a.value!==o.textureCount&&e.gl.uniform1i(a.location,o.textureCount),o.textureCount++)}else s instanceof Pt}var Ks=[(e,t,r,o,s)=>{let i=o[e].toArray(!0);t[r]=i[0],t[r+1]=i[1],t[r+2]=i[2],t[r+4]=i[3],t[r+5]=i[4],t[r+6]=i[5],t[r+8]=i[6],t[r+9]=i[7],t[r+10]=i[8]},(e,t,r,o,s)=>{s=o[e],t[r]=s.x,t[r+1]=s.y,t[r+2]=s.width,t[r+3]=s.height},(e,t,r,o,s)=>{s=o[e],t[r]=s.x,t[r+1]=s.y},(e,t,r,o,s)=>{s=o[e],t[r]=s.red,t[r+1]=s.green,t[r+2]=s.blue,t[r+3]=s.alpha},(e,t,r,o,s)=>{s=o[e],t[r]=s.red,t[r+1]=s.green,t[r+2]=s.blue}],Ws={f32:(e,t,r,o,s)=>{t[r]=s},i32:(e,t,r,o,s)=>{t[r]=s},"vec2<f32>":(e,t,r,o,s)=>{t[r]=s[0],t[r+1]=s[1]},"vec3<f32>":(e,t,r,o,s)=>{t[r]=s[0],t[r+1]=s[1],t[r+2]=s[2]},"vec4<f32>":(e,t,r,o,s)=>{t[r]=s[0],t[r+1]=s[1],t[r+2]=s[2],t[r+3]=s[3]},"mat2x2<f32>":(e,t,r,o,s)=>{t[r]=s[0],t[r+1]=s[1],t[r+2]=s[2],t[r+3]=s[3]},"mat3x3<f32>":(e,t,r,o,s)=>{t[r]=s[0],t[r+1]=s[1],t[r+2]=s[2],t[r+4]=s[3],t[r+5]=s[4],t[r+6]=s[5],t[r+8]=s[6],t[r+9]=s[7],t[r+10]=s[8]},"mat4x4<f32>":(e,t,r,o,s)=>{for(let i=0;i<16;i++)t[r+i]=s[i]},"mat3x2<f32>":(e,t,r,o,s)=>{for(let i=0;i<6;i++)t[r+(i/3|0)*4+i%3]=s[i]},"mat4x2<f32>":(e,t,r,o,s)=>{for(let i=0;i<8;i++)t[r+(i/4|0)*4+i%4]=s[i]},"mat2x3<f32>":(e,t,r,o,s)=>{for(let i=0;i<6;i++)t[r+(i/2|0)*4+i%2]=s[i]},"mat4x3<f32>":(e,t,r,o,s)=>{for(let i=0;i<12;i++)t[r+(i/4|0)*4+i%4]=s[i]},"mat2x4<f32>":(e,t,r,o,s)=>{for(let i=0;i<8;i++)t[r+(i/2|0)*4+i%2]=s[i]},"mat3x4<f32>":(e,t,r,o,s)=>{for(let i=0;i<12;i++)t[r+(i/3|0)*4+i%3]=s[i]}},$s={f32:(e,t,r,o,s)=>{t[r]=s},i32:(e,t,r,o,s)=>{t[r]=s},"vec2<f32>":(e,t,r,o,s)=>{t[r]=s[0],t[r+1]=s[1]},"vec3<f32>":(e,t,r,o,s)=>{t[r]=s[0],t[r+1]=s[1],t[r+2]=s[2]},"vec4<f32>":(e,t,r,o,s)=>{t[r]=s[0],t[r+1]=s[1],t[r+2]=s[2],t[r+3]=s[3]},"mat2x2<f32>":(e,t,r,o,s)=>{t[r]=s[0],t[r+1]=s[1],t[r+4]=s[2],t[r+5]=s[3]},"mat3x3<f32>":(e,t,r,o,s)=>{t[r]=s[0],t[r+1]=s[1],t[r+2]=s[2],t[r+4]=s[3],t[r+5]=s[4],t[r+6]=s[5],t[r+8]=s[6],t[r+9]=s[7],t[r+10]=s[8]},"mat4x4<f32>":(e,t,r,o,s)=>{for(let i=0;i<16;i++)t[r+i]=s[i]},"mat3x2<f32>":(e,t,r,o,s)=>{for(let i=0;i<6;i++)t[r+(i/3|0)*4+i%3]=s[i]},"mat4x2<f32>":(e,t,r,o,s)=>{for(let i=0;i<8;i++)t[r+(i/4|0)*4+i%4]=s[i]},"mat2x3<f32>":(e,t,r,o,s)=>{for(let i=0;i<6;i++)t[r+(i/2|0)*4+i%2]=s[i]},"mat4x3<f32>":(e,t,r,o,s)=>{for(let i=0;i<12;i++)t[r+(i/4|0)*4+i%4]=s[i]},"mat2x4<f32>":(e,t,r,o,s)=>{for(let i=0;i<8;i++)t[r+(i/2|0)*4+i%2]=s[i]},"mat3x4<f32>":(e,t,r,o,s)=>{for(let i=0;i<12;i++)t[r+(i/3|0)*4+i%3]=s[i]}};function js(e){return Xs(e,$s,t=>{let r=Math.max(Oo[t.data.type]/16,1),o=t.data.value.length/t.data.size,s=(4-o%4)%4;return(i,n,a,c,l)=>{let u=0;for(let h=0;h<t.data.size*r;h++){for(let d=0;d<o;d++)n[a++]=l[u++];a+=s}}})}function Ys(e){return Xs(e,Ws,t=>{let{size:r,align:o}=No[t.data.type],s=(Math.max(r,o)-r)/4;return(i,n,a,c,l)=>{let u=0;for(let h=0;h<t.data.size;h++){for(let d=0;d<r/4;d++)n[a++]=l[u++];a+=s}}})}function Xs(e,t,r){let o={};for(let s in e){let i=e[s],n=i.data,a=!1;o[n.name]={offset:i.offset/4,func:null};for(let c=0;c<pe.length;c++){let l=pe[c];if(n.type===l.type&&l.test(n)){o[n.name].func=Ks[c],a=!0;break}}a||(n.size===1?o[n.name].func=t[n.type]:o[n.name].func=r(i))}return(s,i,n,a)=>{for(let c in o)o[c].func(c,i,a+o[c].offset,s,s[c])}}var Qs={f32(e,t,r,o,s,i,n){r!==o&&(t.value=o,n.uniform1f(s[e].location,o))},"vec2<f32>"(e,t,r,o,s,i,n){(r[0]!==o[0]||r[1]!==o[1])&&(r[0]=o[0],r[1]=o[1],n.uniform2f(s[e].location,o[0],o[1]))},"vec3<f32>"(e,t,r,o,s,i,n){(r[0]!==o[0]||r[1]!==o[1]||r[2]!==o[2])&&(r[0]=o[0],r[1]=o[1],r[2]=o[2],n.uniform3f(s[e].location,o[0],o[1],o[2]))},"vec4<f32>"(e,t,r,o,s,i,n){(r[0]!==o[0]||r[1]!==o[1]||r[2]!==o[2]||r[3]!==o[3])&&(r[0]=o[0],r[1]=o[1],r[2]=o[2],r[3]=o[3],n.uniform4f(s[e].location,o[0],o[1],o[2],o[3]))},i32(e,t,r,o,s,i,n){r!==o&&(t.value=o,n.uniform1i(s[e].location,o))},"vec2<i32>"(e,t,r,o,s,i,n){(r[0]!==o[0]||r[1]!==o[1])&&(r[0]=o[0],r[1]=o[1],n.uniform2i(s[e].location,o[0],o[1]))},"vec3<i32>"(e,t,r,o,s,i,n){(r[0]!==o[0]||r[1]!==o[1]||r[2]!==o[2])&&(r[0]=o[0],r[1]=o[1],r[2]=o[2],n.uniform3i(s[e].location,o[0],o[1],o[2]))},"vec4<i32>"(e,t,r,o,s,i,n){(r[0]!==o[0]||r[1]!==o[1]||r[2]!==o[2]||r[3]!==o[3])&&(r[0]=o[0],r[1]=o[1],r[2]=o[2],r[3]=o[3],n.uniform4i(s[e].location,o[0],o[1],o[2],o[3]))},u32(e,t,r,o,s,i,n){r!==o&&(t.value=o,n.uniform1ui(s[e].location,o))},"vec2<u32>"(e,t,r,o,s,i,n){(r[0]!==o[0]||r[1]!==o[1])&&(r[0]=o[0],r[1]=o[1],n.uniform2ui(s[e].location,o[0],o[1]))},"vec3<u32>"(e,t,r,o,s,i,n){(r[0]!==o[0]||r[1]!==o[1]||r[2]!==o[2])&&(r[0]=o[0],r[1]=o[1],r[2]=o[2],n.uniform3ui(s[e].location,o[0],o[1],o[2]))},"vec4<u32>"(e,t,r,o,s,i,n){(r[0]!==o[0]||r[1]!==o[1]||r[2]!==o[2]||r[3]!==o[3])&&(r[0]=o[0],r[1]=o[1],r[2]=o[2],r[3]=o[3],n.uniform4ui(s[e].location,o[0],o[1],o[2],o[3]))},bool(e,t,r,o,s,i,n){r!==o&&(t.value=o,n.uniform1i(s[e].location,o))},"vec2<bool>"(e,t,r,o,s,i,n){(r[0]!==o[0]||r[1]!==o[1])&&(r[0]=o[0],r[1]=o[1],n.uniform2i(s[e].location,o[0],o[1]))},"vec3<bool>"(e,t,r,o,s,i,n){(r[0]!==o[0]||r[1]!==o[1]||r[2]!==o[2])&&(r[0]=o[0],r[1]=o[1],r[2]=o[2],n.uniform3i(s[e].location,o[0],o[1],o[2]))},"vec4<bool>"(e,t,r,o,s,i,n){(r[0]!==o[0]||r[1]!==o[1]||r[2]!==o[2]||r[3]!==o[3])&&(r[0]=o[0],r[1]=o[1],r[2]=o[2],r[3]=o[3],n.uniform4i(s[e].location,o[0],o[1],o[2],o[3]))},"mat2x2<f32>"(e,t,r,o,s,i,n){n.uniformMatrix2fv(s[e].location,!1,o)},"mat3x3<f32>"(e,t,r,o,s,i,n){n.uniformMatrix3fv(s[e].location,!1,o)},"mat4x4<f32>"(e,t,r,o,s,i,n){n.uniformMatrix4fv(s[e].location,!1,o)}},Zs={f32(e,t,r,o,s,i,n){n.uniform1fv(s[e].location,o)},"vec2<f32>"(e,t,r,o,s,i,n){n.uniform2fv(s[e].location,o)},"vec3<f32>"(e,t,r,o,s,i,n){n.uniform3fv(s[e].location,o)},"vec4<f32>"(e,t,r,o,s,i,n){n.uniform4fv(s[e].location,o)},"mat2x2<f32>"(e,t,r,o,s,i,n){n.uniformMatrix2fv(s[e].location,!1,o)},"mat3x3<f32>"(e,t,r,o,s,i,n){n.uniformMatrix3fv(s[e].location,!1,o)},"mat4x4<f32>"(e,t,r,o,s,i,n){n.uniformMatrix4fv(s[e].location,!1,o)},i32(e,t,r,o,s,i,n){n.uniform1iv(s[e].location,o)},"vec2<i32>"(e,t,r,o,s,i,n){n.uniform2iv(s[e].location,o)},"vec3<i32>"(e,t,r,o,s,i,n){n.uniform3iv(s[e].location,o)},"vec4<i32>"(e,t,r,o,s,i,n){n.uniform4iv(s[e].location,o)},u32(e,t,r,o,s,i,n){n.uniform1iv(s[e].location,o)},"vec2<u32>"(e,t,r,o,s,i,n){n.uniform2iv(s[e].location,o)},"vec3<u32>"(e,t,r,o,s,i,n){n.uniform3iv(s[e].location,o)},"vec4<u32>"(e,t,r,o,s,i,n){n.uniform4iv(s[e].location,o)},bool(e,t,r,o,s,i,n){n.uniform1iv(s[e].location,o)},"vec2<bool>"(e,t,r,o,s,i,n){n.uniform2iv(s[e].location,o)},"vec3<bool>"(e,t,r,o,s,i,n){n.uniform3iv(s[e].location,o)},"vec4<bool>"(e,t,r,o,s,i,n){n.uniform4iv(s[e].location,o)}},Js=[(e,t,r,o,s,i,n)=>{n.uniformMatrix3fv(s[e].location,!1,i[e].toArray(!0))},(e,t,r,o,s,i,n)=>{r=s[e].value,o=i[e],(r[0]!==o.x||r[1]!==o.y||r[2]!==o.width||r[3]!==o.height)&&(r[0]=o.x,r[1]=o.y,r[2]=o.width,r[3]=o.height,n.uniform4f(s[e].location,o.x,o.y,o.width,o.height))},(e,t,r,o,s,i,n)=>{r=s[e].value,o=i[e],(r[0]!==o.x||r[1]!==o.y)&&(r[0]=o.x,r[1]=o.y,n.uniform2f(s[e].location,o.x,o.y))},(e,t,r,o,s,i,n)=>{r=s[e].value,o=i[e],(r[0]!==o.red||r[1]!==o.green||r[2]!==o.blue||r[3]!==o.alpha)&&(r[0]=o.red,r[1]=o.green,r[2]=o.blue,r[3]=o.alpha,n.uniform4f(s[e].location,o.red,o.green,o.blue,o.alpha))},(e,t,r,o,s,i,n)=>{r=s[e].value,o=i[e],(r[0]!==o.red||r[1]!==o.green||r[2]!==o.blue)&&(r[0]=o.red,r[1]=o.green,r[2]=o.blue,n.uniform3f(s[e].location,o.red,o.green,o.blue))}];function ei(e,t){let r={};for(let o in e.uniformStructures){if(!t[o])continue;let s=e.uniformStructures[o],i=!1;for(let n=0;n<pe.length;n++){let a=pe[n];if(s.type===a.type&&a.test(s)){r[o]=Js[n],i=!0;break}}if(!i){let n=s.size===1?Qs:Zs;r[o]=n[s.type]}}return(o,s,i)=>{let n=i.gl;for(let a in r){let c=s[a],l=o[a],u=o[a].value;r[a](a,l,u,c,o,s,n)}}}function Cc(){Object.assign(Wo.prototype,{_unsafeEvalCheck(){}}),Object.assign(ko.prototype,{_systemCheck(){}}),Object.assign(Ht.prototype,{_generateUniformsSync:ei}),Object.assign(Gt.prototype,{_generateUboSync:js}),Object.assign(qt.prototype,{_generateUboSync:Ys}),Object.assign(Go.prototype,{_generateShaderSync:qs}),Object.assign($o.prototype,{generateParticleUpdate:zs})}Cc();function ir(e){let t=e.value;return!t||typeof t!="object"?null:e.type==="mat4x4<f32>"&&t.elements?.length===16?r=>r.elements:e.type==="mat3x3<f32>"&&t.elements?.length===9?r=>r.elements:e.type!=="vec3<f32>"||t.red!==void 0?null:(e.size??1)===1&&t.x!==void 0?r=>[r.x,r.y,r.z]:t.r!==void 0&&t.g!==void 0&&t.b!==void 0?r=>[r.r,r.g,r.b]:null}function ti(e,t,r){if(r.length===9)for(let o=0;o<9;o++)e[t+o+Math.floor(o/3)]=r[o];else for(let o=0;o<r.length;o++)e[t+o]=r[o]}function Gr(e,t,r){let o=/^(?:vec([234])<)?[iu]32>?$/.exec(e);if(!o)return null;let s=Number(o[1]??1),i=r||s===3?4:s;return Array.from({length:t*s},(n,a)=>Math.floor(a/s)*i+a%s)}for(let[e,t]of[[Gt,!0],[qt,!1]]){let r=e.prototype._generateUboSync;e.prototype._generateUboSync=function(o){let s=o.map(a=>({name:a.data.name,at:a.offset/4,read:ir(a.data)})).filter(a=>a.read),i=o.map(a=>({name:a.data.name,at:a.offset/4,to:Gr(a.data.type,a.data.size??1,t)})).filter(a=>a.to),n=r.call(this,o.filter(a=>!ir(a.data)&&!Gr(a.data.type,a.data.size??1,t)));return(a,c,l,u)=>{n(a,c,l,u);for(let h of s)ti(c,u+h.at,h.read(a[h.name]));for(let h of i){let d=a[h.name];for(let m=0;m<h.to.length;m++)l[u+h.at+h.to[m]]=typeof d=="number"?d:d[m]}}}}var ri=Ht.prototype,Sc=ri._generateUniformsSync;ri._generateUniformsSync=function(e,t){let r=[],o={...t};for(let i in e.uniformStructures){let n=t[i]&&ir(e.uniformStructures[i]);n&&(r.push({name:i,type:e.uniformStructures[i].type,read:n}),delete o[i])}let s=Sc.call(this,e,o);return(i,n,a,...c)=>{s(i,n,a,...c);let l=a.gl;for(let u of r){let h=u.read(n[u.name]);u.type==="mat4x4<f32>"?l.uniformMatrix4fv(i[u.name].location,!1,h):u.type==="mat3x3<f32>"?l.uniformMatrix3fv(i[u.name].location,!1,h):l.uniform3f(i[u.name].location,h[0],h[1],h[2])}}};var oi=class{label;tracks;duration=0;constructor(e){this.label=e.label,this.tracks=e.tracks||[],this.duration=e.duration??this._getDuration()}_getDuration(){let e=0;for(let t=0;t<this.tracks.length;t++){let r=this.tracks[t],o=r.times[r.times.length-1];o>e&&(e=o)}return e}};var k=class nr extends ht{static defaultOptions={topology:"triangle-list",shrinkBuffersToFit:!1,interleave:!1,quantizeNormals:!0,quantizeTangents:!0};static _empty=null;static get EMPTY(){return nr._empty??=(()=>{let t=new nr({attributes:{}});return t.destroy=Ho,t})()}bounds3D;boundsSphere;get vertexCount(){return ds(this.attributes)}_geometryAtlasAllocation=null;_atlasVacated=!1;_meshes=new mt("_geometryMeshIndex");_geometryDataIndex=-1;_captureTick=-1;_geometryDataStore=null;dynamic;morphTargetCount=0;_morphDeltaBase=-1;_morphDeltaFloats=0;_morphStore=null;hasMorphNormals;_morphBoundsExpansion=0;_morphTargets=null;_attributeKey=null;_destroyed=!1;get attributeKey(){if(this._attributeKey)return this._attributeKey;let t=this.attributes,r=Object.keys(t).sort(),o="";for(let s=0;s<r.length;s++){let i=r[s],n=t[i];n.instance||(o+=`${i}:${n.format}|`)}return this._attributeKey=o,o}constructor(t){t={...nr.defaultOptions,...t};let{positions:r,uvs:o,normals:s,tangents:i,joints:n,weights:a,colors:c,colors1:l}=t,u=t.shrinkBuffersToFit,h={};if(t.attributes)h=t.attributes;else if(t.interleave)h=us(t,u);else{let d=(m,f,p,g,_)=>{let w=cs(m,f,p,g,_);if(!w)return;let v=new Dt({data:w.data,label:`attribute-mesh-${f.toLowerCase().substring(1)}`,shrinkToFit:u,usage:ve.VERTEX|ve.COPY_DST});h[f]={buffer:v,format:w.format,stride:w.size*w.data.BYTES_PER_ELEMENT,offset:0}};d(r,"aPosition",3),d(o,"aUV",2),d(s,"aNormal",3,"norm",t.quantizeNormals??!0),d(i,"aTangent",4,"norm",t.quantizeTangents??!0),d(n,"aJoints",4,"int"),d(a,"aWeights",4,"norm"),d(c,"aColor",4,"norm"),d(l,"aColor1",4,"norm")}if(super({attributes:h,indexBuffer:t.indices instanceof Dt?t.indices:ms(t.indices,h,u),indexCount:t.indexCount,topology:t.topology}),this._morphTargets=t.morphTargets??null,this.morphTargetCount=t.morphTargets?.length??0,this.hasMorphNormals=this.morphTargetCount>0&&t.morphTargets.every(d=>!!d.normals),this.dynamic=t.dynamic??!1,t.bounds3D)this.bounds3D=t.bounds3D;else if(r){let{data:d,format:m}=as(r);if(m&&!m.startsWith("float32"))throw new Error(`[Geometry3D] ${m} positions need bounds3D: only float positions are scanned for it.`);this.bounds3D=hs(d)}else this.bounds3D=new te;this.boundsSphere=new re().setFromBox(this.bounds3D)}destroy(t){this._destroyed||(this._geometryAtlasAllocation?.atlas.remove(this),this._geometryDataStore?.remove(this),this._geometryDataStore=null,this._morphStore?.freeDeltas(this),super.unload(),this._meshes.clear(),this._destroyed=!0,super.destroy(t))}unload(){if(this._destroyed)return;let t=this._geometryAtlasAllocation;t?.atlas.remove(this);let r=this.buffers;for(let s=0;s<r.length;s++)r[s].unload();if(super.unload(),t===null&&!this.dynamic)return;let o=this._meshes.items;for(let s=0;s<o.length;s++)o[s]._markBatchDirty()}get positions(){return this.attributes.aPosition.buffer.data}set positions(t){this.attributes.aPosition.buffer.data=t}get uvs(){return this.attributes.aUV?.buffer.data}set uvs(t){this.attributes.aUV&&(this.attributes.aUV.buffer.data=t)}get normals(){return this.attributes.aNormal?.buffer.data}set normals(t){this.attributes.aNormal&&(this.attributes.aNormal.buffer.data=t)}get tangents(){return this.attributes.aTangent?.buffer.data}set tangents(t){this.attributes.aTangent&&(this.attributes.aTangent.buffer.data=t)}get indices(){return this.indexBuffer.data}set indices(t){this.indexBuffer.data=t}};function si(e){return e.geometry instanceof k}function ar(e,t){return t===null?null:typeof t=="string"?t==="box"?si(e)?e.geometry.bounds3D:rs(e,new te,!1):t==="geometry"?si(e)?e.geometry:(j("hitVolume: 'geometry' requires a Mesh3D \u2014 plain Container3D has no geometry; ignoring hitVolume"),null):(j(`hitVolume: unsupported string '${String(t)}'. Expected 'box' or 'geometry'; ignoring hitVolume`),null):t instanceof te?t:t instanceof re?t.radius<0?(j("hitVolume: Sphere has a negative radius (empty) \u2014 ignoring hitVolume. Did you omit the radius argument?"),null):t:t instanceof k||typeof t.raycast=="function"&&typeof t.boundingRadiusSq=="number"?t:(j("hitVolume: expected Box, Sphere, Geometry3D, an IHitVolume3D, string shorthand, or null; ignoring hitVolume"),null)}var Nr=class{weights;_weightIndex=0;_slot=-1;_slotSize=0;_store=null;constructor(e){this.weights=e}};var zr=new re,ue=class ii extends W{static defaultOptions={castShadow:!0,receiveShadow:!0,billboardMode:"none"};_geometry;_material;_placeholderMask=0;_billboardMode;_worldBoundsSphere=null;_worldBoundsCacheId=-1;skeleton;receiveShadow;_morph;_enabledPassBits=0;_disabledPassBits=0;_passCache=Object.create(null);_storeIndex=-1;_lastBonePitIndex=-1;_sortKey=0;_batchDirty=!0;didRenderableUpdate=!1;_geometryMeshIndex=-1;_materialMeshIndex=-1;_lastRenderPass=0;_lastDescriptorDirtyId=-1;_lastWorldVisible=1;_skinnedMeshIndex=-1;_morphedMeshIndex=-1;_allMeshIndex=-1;constructor(t={}){let{geometry:r=k.EMPTY,material:o=Ie.EMPTY,skeleton:s,castShadow:i,receiveShadow:n,billboardMode:a,weights:c,hitVolume:l,width:u,height:h,depth:d,parent:m,...f}={...ii.defaultOptions,...$(t)};super({label:"Mesh3D",...f}),this._geometry=r,this._material=o,this._updatePlaceholderMask(),this.skeleton=s,i&&(this._enabledPassBits=G.SHADOW),this.receiveShadow=n,this._billboardMode=a,r.morphTargetCount>0&&(this._morph=new Nr(c??new Float32Array(r.morphTargetCount))),l!==void 0&&(this.hitVolume=l),u!==void 0&&(this.width=u),h!==void 0&&(this.height=h),d!==void 0&&(this.depth=d),m?.addChild(this)}get weights(){return this._morph?.weights}set weights(t){this._morph&&t&&(this._morph.weights=t)}get geometry(){return this._geometry}set geometry(t){this._geometry!==t&&(this._view3d&&(this._geometry._meshes.remove(this),t._meshes.add(this)),this._geometry=t,this._markBatchDirty(),this._markStoreDirty(),this._worldBoundsCacheId=-1,this._updatePlaceholderMask(),t.morphTargetCount!==(this._morph?.weights.length??0)&&this._replaceMorph(),typeof this._hitVolumeInput=="string"&&(this._hitVolumeResolved=ar(this,this._hitVolumeInput)))}_replaceMorph(){let t=this._morph;t?._store?.freeSlot(t);let r=this._geometry.morphTargetCount,o=r>0?new Nr(new Float32Array(r)):void 0;this._morph=o;let s=this._view3d;s&&(t&&!o?s._morphedMeshes.remove(this):!t&&o&&s._morphedMeshes.add(this))}_getDefaultHitVolume(){return this._geometry.bounds3D}get material(){return this._material}set material(t){this._material!==t&&(this._view3d&&(this._material._meshes.remove(this),t._meshes.add(this)),this._material=t,this._markBatchDirty(),this._markStoreDirty(),this._lastDescriptorDirtyId=-1,this._updatePlaceholderMask())}_updatePlaceholderMask(){this._placeholderMask=this._geometry===k.EMPTY||this._material===Ie.EMPTY?0:-1}_markBatchDirty(){this._batchDirty=!0,this._queueMeshUpdate()}_markStoreDirty(){this._storeDirty=!0,this._queueMeshUpdate()}_queueMeshUpdate(){this.didRenderableUpdate||!this._view3d||(this.didRenderableUpdate=!0,this._view3d._onRenderableUpdate(this))}get castShadow(){return(this._enabledPassBits&G.SHADOW)!==0}set castShadow(t){t?this._enablePassBit(G.SHADOW):this._disablePassBit(G.SHADOW)}enablePass(t){this._enablePassBit(kr.getOrAllocate(t))}disablePass(t){let r=kr.get(t);r!==void 0&&this._disablePassBit(r)}_enablePassBit(t){this._enabledPassBits&t||(this._enabledPassBits|=t,this._disabledPassBits&=~t,this._markBatchDirty())}_disablePassBit(t){this._disabledPassBits&t||(this._enabledPassBits&=~t,this._disabledPassBits|=t,this._queueMeshUpdate())}get billboardMode(){return this._billboardMode}set billboardMode(t){this._billboardMode!==t&&(this._billboardMode=t,this._markBatchDirty())}get renderPassMask(){let t=this._material._passBit,r=(this._enabledPassBits|t)&~this._disabledPassBits&this._placeholderMask;return t&(G.TRANSPARENT|G.TRANSMISSION)?r&~G.SHADOW:r}get boundingSphere(){let t=this._worldBoundsSphere||=new re;if(this._worldBoundsCacheId!==this._worldTransformId){this._worldBoundsCacheId=this._worldTransformId;let r=this._geometry;r.dynamic?t.makeEmpty():this._morph&&r._morphBoundsExpansion>0?(zr.copyFrom(r.boundsSphere),zr.radius+=r._morphBoundsExpansion,zr.applyMatrix4(this.worldTransform,t)):r.boundsSphere.applyMatrix4(this.worldTransform,t)}return t}invalidate(){this._markBatchDirty()}unload(){this.destroyed||(super.unload(),this._geometry.unload(),this._markBatchDirty(),this._markStoreDirty())}_storeWorldTransform(){let t=this._storeIndex;if(t<0){this._markStoreDirty();return}let r=this._view3d._sceneBatch.storeBuffer,o=this.worldTransform;if(r.writeWorldTransform(t,o.elements64),r.writesSpheres){let s=this._geometry;r.writeBoundingSphere(t,o.elements,0,s,this._morph?s._morphBoundsExpansion:0)}}_storeWorldVisible(){if(this._worldVisible===this._lastWorldVisible)return;this._lastWorldVisible=this._worldVisible;let t=this._view3d._sceneBatch;this._storeIndex<0?this._markStoreDirty():t.storeBuffer.writeVisibility(this._storeIndex,this._worldVisible),t._visibilityDirtyId++}destroy(t){this.destroyed||(super.destroy(t),this._passCache=Object.create(null),this._storeIndex=-1,this._allMeshIndex=-1,this._geometry._meshes.remove(this),this._material._meshes.remove(this),this._skinnedMeshIndex=-1,this._morphedMeshIndex=-1,qe(t,"geometry")&&this._destroyGeometry(),qe(t,"material")&&this._material.destroy(t),this._geometry=null,this._material=null)}_destroyGeometry(){this._geometry.destroy(!0)}};var ni=class cr{animation;player;time=0;animationSpeed=1;loop=!0;weight=1;onComplete=null;onLoop=null;_playing=!1;_completed=!1;_looped=!1;_trackIndices;_accumulators=[];static _scratchBuffer=new Float32Array(4);constructor(t,r){this.player=t,this.animation=r,this._trackIndices=new Int32Array(r.tracks.length);for(let o=0;o<r.tracks.length;o++)r.tracks[o].valueSize>cr._scratchBuffer.length&&(cr._scratchBuffer=new Float32Array(r.tracks[o].valueSize))}get playing(){return this._playing}play(){return this._playing||this.player.destroyed?this:(this._playing=!0,this.player._activate(this),this)}stop(){return this._playing?(this._playing=!1,this.player._deactivate(),this):this}gotoAndPlay(t){return this.time=t,this.play()}gotoAndStop(t){return this.player.destroyed?this:(this.stop(),this.time=t,this._applyPose(),this)}_update(t){if(!this._playing)return;let r=this.animation.duration,o=this.time+t*this.animationSpeed;(o>=r||o<0)&&(this.loop?r>0?(o%=r,o<0&&(o+=r),this._looped=!0):o=0:(o=o<0?0:r,this._completed=!0,this.stop())),this.time=o;let s=this.weight;if(s===0)return;let i=cr._scratchBuffer,n=this.animation.tracks,a=this._accumulators,c=this._trackIndices;if(a.length!==0)for(let l=0;l<n.length;l++){let u=n[l],h=a[l];if(!h)continue;let d=c[l];if(!h.dirty)c[l]=u.evaluate(this.time,d,h.values),h.weight=s,h.dirty=!0;else{c[l]=u.evaluate(this.time,d,i);let m=h.weight+s;m>0&&u.blendInto(h.values,i,s/m),h.weight=m}}}_emitCallbacks(){this._looped&&(this._looped=!1,this.onLoop?.()),this._completed&&(this._completed=!1,this.onComplete?.())}_applyPose(){this.player._bind(this);let t=this.animation.tracks,r=this._accumulators,o=this._trackIndices;for(let s=0;s<t.length;s++){let i=r[s];o[s]=t[s].evaluate(this.time,o[s],i.values),i.binding.apply(i.values)}}};var se=class{};var ai=class extends se{_target;constructor(e){super(),this._target=e}apply(e){let t=this._target,r=e.length;for(let o=0;o<r;o++)t[o]=e[o]}};var ci=class extends se{_target;_key;constructor(e,t){super(),this._target=e,this._key=t}apply(e){this._target[this._key]=e[0]}};var li=class extends se{_target;constructor(e){super(),this._target=e}apply(e){let t=e[0],r=e[1],o=e[2],s=e[3],i=t*t+r*r+o*o+s*s;if(i===0){this._target.set(0,0,0,1);return}let n=1/Math.sqrt(i);this._target.set(t*n,r*n,o*n,s*n)}};var hi=class extends se{_skel;_offset3;constructor(e,t){super(),this._skel=e,this._offset3=t}apply(e){let t=this._offset3,r=this._skel.localPosition;r[t]=e[0],r[t+1]=e[1],r[t+2]=e[2],this._skel.dirty=!0}};var ui=class extends se{_skel;_offset4;constructor(e,t){super(),this._skel=e,this._offset4=t}apply(e){let t=this._offset4,r=this._skel.localRotation,o=e[0],s=e[1],i=e[2],n=e[3],a=o*o+s*s+i*i+n*n,c=a>0?1/Math.sqrt(a):0;r[t]=o*c,r[t+1]=s*c,r[t+2]=i*c,r[t+3]=c===0?1:n*c,this._skel.dirty=!0}};var di=class extends se{_skel;_offset3;constructor(e,t){super(),this._skel=e,this._offset3=t}apply(e){let t=this._offset3,r=this._skel.localScale;r[t]=e[0],r[t+1]=e[1],r[t+2]=e[2],this._skel.dirty=!0}};var mi=class extends se{_target;constructor(e){super(),this._target=e}apply(e){this._target.set(e[0],e[1],e[2])}};var fi=class extends se{apply(){}};function pi(e){if(e.skeleton&&e.boneIndex!==void 0&&e.boneIndex!==-1){let s=e.boneIndex;switch(e.channel){case"position":return new hi(e.skeleton,s*3);case"quaternion":return new ui(e.skeleton,s*4);case"scale":return new di(e.skeleton,s*3)}}let t=e.target;if(!t)return new fi;let r=e.channel,o=t[r];return o instanceof H||o instanceof ts?new mi(o):o instanceof He||o instanceof es?new li(o):typeof o=="number"?new ci(t,r):Dc(o)?new ai(o):new fi}function Dc(e){return Array.isArray(e)||e instanceof Float32Array||e instanceof Float64Array}var gi=class{binding;values;weight=0;dirty=!1;constructor(e,t){this.binding=e,this.values=new Float32Array(t)}};var _i=class xi{static defaultOptions={autoUpdate:!0,autoPlay:!1};target;_states=[];_stateCache=new Map;_animations=new Map;_animationLabels=null;_autoUpdate;_isConnectedToTicker=!1;_updating=!1;_destroyed=!1;_accumulators={};_accumulatorList=[];_nodeMap;_onTick=t=>{this.update(t)};constructor(t){let{target:r,animations:o,nodeMap:s,autoUpdate:i,autoPlay:n}={...xi.defaultOptions,...$(t)};this.target=r,this._nodeMap=s,this._autoUpdate=i,o&&this.addAnimations(o);let a=n===!0?this.animationLabels[0]:n;typeof a=="string"&&this.play(a)}get animationLabels(){return this._animationLabels??=Array.from(this._animations.keys())}addAnimations(t){Array.isArray(t)?t.forEach(r=>this._animations.set(r.label,r)):Object.entries(t).forEach(([r,o])=>this._animations.set(r,o)),this._animationLabels=null}getAnimation(t){return this._animations.get(t)}play(t){return this.getState(t).play()}stop(){let t=this._states,r=this._updating;this._updating=!0;for(let o=0;o<t.length;o++)t[o].stop();this._updating=r,r||this._removeStopped()}get playing(){let t=this._states;for(let r=0;r<t.length;r++)if(t[r].playing)return!0;return!1}getState(t){if(typeof t=="string"){let o=this._animations.get(t);if(!o)throw new Error(`[AnimationPlayer] Animation "${t}" is not registered.`);t=o}let r=this._stateCache.get(t);return r||(r=new ni(this,t),this._stateCache.set(t,r)),r}get autoUpdate(){return this._autoUpdate}set autoUpdate(t){t!==this._autoUpdate&&(this._autoUpdate=t,this._autoUpdate?this.playing&&this._connectTicker():this._disconnectTicker())}_activate(t){this._destroyed||(this._states.indexOf(t)===-1&&this._states.push(t),this._bind(t),this._autoUpdate&&this._connectTicker())}_bind(t){if(t._accumulators.length>0)return;let r=t.animation.tracks;for(let o=0;o<r.length;o++)t._accumulators[o]=this._getAccumulator(r[o])}_deactivate(){this._updating||this._removeStopped()}update(t){let r=t?t.deltaMS/1e3:.016666666666666666,o=this._states,s=o.length;this._updating=!0;for(let a=0;a<s;a++)o[a]._update(r);let i=this._accumulatorList,n=i.length;for(let a=0;a<n;a++){let c=i[a];c.dirty&&(c.binding.apply(c.values),c.dirty=!1,c.weight=0)}for(let a=0;a<s;a++)if(o[a]._emitCallbacks(),this._destroyed)return;this._updating=!1,this._removeStopped()}get destroyed(){return this._destroyed}destroy(){this._destroyed||(this._destroyed=!0,this._updating=!1,this._disconnectTicker(),this.stop(),this._stateCache.forEach(t=>{t.onComplete=null,t.onLoop=null}),this._states.length=0,this._stateCache.clear(),this._animations.clear(),this._animationLabels=null,this._accumulators={},this._accumulatorList.length=0)}_removeStopped(){let t=this._states,r=0;for(let o=0;o<t.length;o++)t[o].playing&&(t[r++]=t[o]);t.length=r,r===0&&this._disconnectTicker()}_connectTicker(){this._isConnectedToTicker||(Lr.shared.add(this._onTick,void 0,jo.HIGH),this._isConnectedToTicker=!0)}_disconnectTicker(){this._isConnectedToTicker&&(Lr.shared.remove(this._onTick),this._isConnectedToTicker=!1)}_getAccumulator(t){let r=t.label;if(this._accumulators[r])return this._accumulators[r];let o=r.split("."),s=o.pop(),i=o.join("."),n,a,c=-1;if(this._nodeMap){let h=parseInt(i,10);if(!isNaN(h)){let d=this._nodeMap[h];d&&(d instanceof W?n=d:(a=d.skeleton,c=d.boneIndex))}}if(!n&&!a){let h=yi(this.target,i);n=h?.node,a=h?.skeleton,c=h?.boneIndex??-1}let l=pi({target:n,channel:s,skeleton:a,boneIndex:c}),u=new gi(l,t.valueSize);return this._accumulators[r]=u,this._accumulatorList.push(u),u}};function yi(e,t){if(e.label===t)return{node:e};if(e instanceof ue&&e.skeleton)try{return{skeleton:e.skeleton,boneIndex:e.skeleton.indexOf(t)}}catch{}for(let r of e.children){let o=yi(r,t);if(o)return o}}function Pc(e,t,r){let o=0,s=r;for(;s-o>1;){let i=o+s>>1;e[i]<=t?o=i:s=i}return o}var ft=class{label;times;values;interpolation;valueSize=0;constructor(e){this.label=e.label,this.times=e.times instanceof Float32Array?e.times:new Float32Array(e.times),this.values=e.values instanceof Float32Array?e.values:new Float32Array(e.values),this.interpolation=e.interpolation||"LINEAR",this.valueSize=e.valueSize??1}blendInto(e,t,r){let o=this.valueSize;for(let s=0;s<o;s++)e[s]+=(t[s]-e[s])*r}evaluate(e,t,r){let o=this.times,s=this.values,i=o.length,n=this.valueSize;if(e<=o[0]){if(this.interpolation==="CUBICSPLINE"){let h=n;for(let d=0;d<n;d++)r[d]=s[h+d]}else for(let h=0;h<n;h++)r[h]=s[h];return 0}if(e>=o[i-1]){if(this.interpolation==="CUBICSPLINE"){let h=(i-1)*3*n+n;for(let d=0;d<n;d++)r[d]=s[h+d]}else{let h=(i-1)*n;for(let d=0;d<n;d++)r[d]=s[h+d]}return i-2}for(o[t]>e&&(t=Pc(o,e,t));t<i-1&&o[t+1]<=e;)t++;let a=t+1;if(this.interpolation==="STEP"){let h=t*n;for(let d=0;d<n;d++)r[d]=s[h+d];return t}let c=o[t],l=o[a]-c,u=(e-c)/l;return this.interpolate(t,a,u,l,r),t}interpolate(e,t,r,o,s){let i=this.values,n=this.valueSize;if(this.interpolation==="CUBICSPLINE"){let a=n*3,c=e*a,l=t*a,u=r*r,h=u*r,d=3*u-2*h,m=h-u,f=1-d,p=m-u+r;for(let g=0;g<n;g++){let _=i[c+n+g],w=i[c+n*2+g]*o,v=i[l+g]*o,x=i[l+n+g];s[g]=f*_+p*w+d*x+m*v}}else{let a=e*n,c=t*n;for(let l=0;l<n;l++){let u=i[a+l],h=i[c+l];s[l]=u+(h-u)*r}}}};var bi=class extends ft{constructor(e){super({...e,valueSize:4})}blendInto(e,t,r){let o=e[0],s=e[1],i=e[2],n=e[3],a=t[0],c=t[1],l=t[2],u=t[3];o*a+s*c+i*l+n*u<0&&(a=-a,c=-c,l=-l,u=-u),e[0]=o+(a-o)*r,e[1]=s+(c-s)*r,e[2]=i+(l-i)*r,e[3]=n+(u-n)*r}interpolate(e,t,r,o,s){if(this.interpolation==="CUBICSPLINE"){super.interpolate(e,t,r,o,s);let i=s[0],n=s[1],a=s[2],c=s[3],l=1/Math.sqrt(i*i+n*n+a*a+c*c);s[0]*=l,s[1]*=l,s[2]*=l,s[3]*=l}else He.slerpFlat(s,0,this.values,e*4,this.values,t*4,r)}};var lr=class extends ft{constructor(e){super({...e,valueSize:3})}blendInto(e,t,r){e[0]+=(t[0]-e[0])*r,e[1]+=(t[1]-e[1])*r,e[2]+=(t[2]-e[2])*r}interpolate(e,t,r,o,s){if(this.interpolation==="CUBICSPLINE"){super.interpolate(e,t,r,o,s);return}let i=this.values,n=e*3,a=t*3,c=i[n],l=i[n+1],u=i[n+2];s[0]=c+(i[a]-c)*r,s[1]=l+(i[a+1]-l)*r,s[2]=u+(i[a+2]-u)*r}};var vi=["right","left","top","bottom","front","back"],wi={extension:{type:fe.LoadParser,name:"loadCubemap"},name:"loadCubemap",id:"cubemap",test(e){return ze(e,".cubemap")},async load(e,t,r){let o=await(await fetch(e)).json(),s=e.substring(0,e.lastIndexOf("/")+1),i=await Promise.all(vi.map(async c=>{let l=s+o[c];return[c,await r.load({src:l,parser:"texture"})]})),n=Object.fromEntries(i),a=Zt.basename(e,".cubemap");return _e.from({faces:n,label:a})},async unload(e,t,r){let o=e.source.faces,s=vi.map(i=>o[i]._sourceOrigin);e.destroy(!0),await r.unload(s)}};var hr={POSITION:"positions",NORMAL:"normals",TEXCOORD_0:"uvs",JOINTS_0:"joints",WEIGHTS_0:"weights",TANGENT:"tangents",COLOR_0:"colors",COLOR_1:"colors1"};function ur(e,t){if(t!==3)return e;let r=e.constructor,o=e.length/3,s=new r(o*4),i=e instanceof Float32Array?1:e instanceof Uint8Array?255:65535;for(let n=0;n<o;n++){let a=n*3,c=n*4;s[c]=e[a],s[c+1]=e[a+1],s[c+2]=e[a+2],s[c+3]=i}return s}var Hr={jsUrl:"https://www.gstatic.com/draco/versioned/decoders/1.5.7/draco_wasm_wrapper.js",wasmUrl:"https://www.gstatic.com/draco/versioned/decoders/1.5.7/draco_decoder.wasm"};var Ic="(function(){let e,t;async function n(e,t){let n=new URL(e,self.location.origin).href,r=new URL(t,self.location.origin).href;importScripts(n);let i=await fetch(r).then(e=>{if(!e.ok)throw Error(`Failed to fetch Draco WASM: ${e.status} ${e.statusText}`);return e.arrayBuffer()});return await self.DracoDecoderModule({wasmBinary:i})}let r={5120:{ctor:Int8Array,bytes:1,dtKey:`DT_INT8`},5121:{ctor:Uint8Array,bytes:1,dtKey:`DT_UINT8`},5122:{ctor:Int16Array,bytes:2,dtKey:`DT_INT16`},5123:{ctor:Uint16Array,bytes:2,dtKey:`DT_UINT16`},5125:{ctor:Uint32Array,bytes:4,dtKey:`DT_UINT32`},5126:{ctor:Float32Array,bytes:4,dtKey:`DT_FLOAT32`}};async function i(n,i){if(!e)throw Error(`Draco decoder not initialized`);let a=await e;t||=new a.Decoder;let o=t,s=new a.DecoderBuffer,c=new a.Mesh,l=0;try{s.Init(new Int8Array(n),n.byteLength);let e=o.DecodeBufferToMesh(s,c);if(!e.ok())throw Error(`Draco decode failed: ${e.error_msg()}`);let t=c.num_faces()*3,u=c.num_points(),d=u<=65535,f=d?2:4;l=a._malloc(t*f),d?o.GetTrianglesUInt16Array(c,t*2,l):o.GetTrianglesUInt32Array(c,t*4,l);let p=new(d?Uint16Array:Uint32Array)(a.HEAPU8.buffer,l,t).slice();a._free(l),l=0;let m={},h=[p.buffer],g=Object.keys(i);for(let e=0;e<g.length;e++){let t=g[e],{dracoId:n,componentType:s}=i[t],d=r[s];if(!d)throw Error(`Unsupported Draco componentType: ${s}`);let f=o.GetAttributeByUniqueId(c,n);if(!f)throw Error(`Draco attribute not found for uniqueId ${n}`);let p=u*f.num_components(),_=p*d.bytes;l=a._malloc(_),o.GetAttributeDataArrayForAllPoints(c,f,a[d.dtKey],_,l);let v=new d.ctor(a.HEAPU8.buffer,l,p).slice();a._free(l),l=0,m[t]=v,h.push(v.buffer)}return{indices:p,attributes:m,transferables:h}}finally{l&&a._free(l),a.destroy(c),a.destroy(s)}}async function a(t){let r=t.data;if(r.type===`init`){e=n(r.jsUrl,r.wasmUrl);return}if(r.type===`decode`)try{let{indices:e,attributes:t,transferables:n}=await i(r.bufferViewBytes,r.attributeIds);self.postMessage({id:r.id,success:!0,indices:e,attributes:t},n)}catch(e){let t=e instanceof Error?e.message:String(e);self.postMessage({id:r.id,success:!1,error:t})}}self.onmessage=a})();",Bc;function Ti(){return Bc??=URL.createObjectURL(new Blob([Ic],{type:"text/javascript;charset=utf-8"}))}var Me,Mc=0,dr={},pt={};function Ci(e){for(let t in pt)pt[t](new Error(`Draco worker: ${e}`)),delete dr[t],delete pt[t];Me?.terminate(),Me=void 0}function Rc(){return Me||(Me=new Worker(Ti()),Me.onmessage=e=>{let{id:t,success:r,indices:o,attributes:s,error:i}=e.data;r&&o&&s?dr[t]?.({indices:o,attributes:s}):pt[t]?.(new Error(i??"Draco decode failed")),delete dr[t],delete pt[t]},Me.onerror=e=>Ci(e.message||"uncaught error"),Me.onmessageerror=()=>Ci("message deserialization failed"),Me.postMessage({type:"init",jsUrl:Hr.jsUrl,wasmUrl:Hr.wasmUrl})),Me}function Si(e,t){let r=Rc(),o=Mc++;return new Promise((s,i)=>{dr[o]=s,pt[o]=i,r.postMessage({type:"decode",id:o,bufferViewBytes:e,attributeIds:t},[e])})}async function Di(e,t,r,o){let s=e.bufferViews[o.bufferView],i=t[s.buffer],n=s.byteOffset??0,a=i.slice(n,n+s.byteLength),c={},l=Object.keys(o.attributes);for(let d=0;d<l.length;d++){let m=l[d],f=r.attributes[m];if(f===void 0)continue;let p=e.accessors[f];c[m]={dracoId:o.attributes[m],componentType:p.componentType}}let u=await Si(a,c),h={indices:u.indices};for(let d=0;d<l.length;d++){let m=l[d];if(!u.attributes[m])continue;let f=hr[m];if(f){let p=u.attributes[m];h[f]=f==="colors"||f==="colors1"?ur(p,e.accessors[r.attributes[m]].type==="VEC3"?3:4):p}else Pe(`pixijs-3d-custom-attribute-${m}`,`[@pixi/3d] custom attribute ${m} skipped`)}return h}var qr;function Ac(){return qr||(qr=(async()=>{let{MeshoptDecoder:e}=await import("./meshopt_decoder-53FGTT62.js");await e.ready;let t=Math.max(1,Math.min((navigator.hardwareConcurrency??4)-1,4));return e.useWorkers(t),e})()),qr}async function Pi(e,t){let r=e.bufferViews;if(!r)return;let o=await Ac();await Promise.all(r.map(async s=>{let i=s.extensions?.EXT_meshopt_compression??s.extensions?.KHR_meshopt_compression;if(!i)return;let n=t[i.buffer],a=new Uint8Array(n,i.byteOffset??0,i.byteLength),c=await o.decodeGltfBufferAsync(i.count,i.byteStride,a,i.mode,i.filter??"NONE"),l=t.length;t.push(c.buffer),s.buffer=l,s.byteOffset=0,s.byteLength=i.count*i.byteStride,delete s.extensions?.EXT_meshopt_compression,delete s.extensions?.KHR_meshopt_compression}))}async function mr(e,t){if(!(e.extensionsUsed?.includes("EXT_meshopt_compression")||e.extensionsUsed?.includes("KHR_meshopt_compression")))return;await Pi(e,t);let r=e.bufferViews;if(!r){t.length=0;return}let o=new Map,s=[];for(let i=0;i<r.length;i++){let n=r[i].buffer;o.has(n)||(o.set(n,s.length),s.push(t[n]))}for(let i=0;i<r.length;i++)r[i].buffer=o.get(r[i].buffer);t.length=0;for(let i=0;i<s.length;i++)t.push(s[i])}var fr=class{textures=[];materials=[];geometries=[];texture={};material={};geometry={};animations={};scene={};destroyed=!1;_descriptor;_imageUrls=[];constructor(e){this._descriptor=e,e.scenes&&e.scenes.forEach(t=>{t.name&&(this.scene[t.name]=t)})}destroy(){if(!this.destroyed){this.destroyed=!0;for(let e of this.geometries)if(e)for(let t of e)t.destroy(!0);for(let e of this.materials)e?.destroy();for(let e of this.textures)e&&!e.destroyed&&!It.has(e)&&e.destroy(!0);this.geometries=null,this.materials=null,this.textures=null,this._imageUrls=null,this.geometry=null,this.material=null,this.texture=null,this.animations=null,this.scene=null}}};var Fc={SCALAR:1,VEC2:2,VEC3:3,VEC4:4},Lc={5126:{raw:"float32",normalized:"float32"},5120:{raw:"sint8",normalized:"snorm8"},5121:{raw:"uint8",normalized:"unorm8"},5122:{raw:"sint16",normalized:"snorm16"},5123:{raw:"uint16",normalized:"unorm16"}},pr={5120:1/127,5121:1/255,5122:1/32767,5123:1/65535};function Ii(e){let t=Fc[e.type];if(!t||t===1)throw new Error(`[accessorToVertexFormat] Unsupported accessor type: ${e.type}`);let r=Lc[e.componentType];if(!r)throw new Error(`[accessorToVertexFormat] Unsupported componentType: ${e.componentType}`);let o=e.componentType===5126,s=t===3?o?"x3":"x4":`x${t}`;return`${e.normalized?r.normalized:r.raw}${s}`}var Kr={5120:Int8Array,5121:Uint8Array,5122:Int16Array,5123:Uint16Array,5125:Uint32Array,5126:Float32Array},Ec={5120:1,5121:1,5122:2,5123:2,5125:4,5126:4},Bi={SCALAR:1,VEC2:2,VEC3:3,VEC4:4,MAT2:4,MAT3:9,MAT4:16};function Re(e,t,r,o=!1){let s=e.accessors[r];if(s.sparse)return kc(e,t,r);let i=e.bufferViews[s.bufferView],n=t[i.buffer],a=s.componentType,c=Kr[a],l=Bi[s.type],u=(i.byteOffset??0)+(s.byteOffset??0),h=Ec[a],d=l*h,m=i.byteStride??d,f=s.count;if(m===d){let x=new c(n,u,f*l);return o?x.slice():x}let p=new c(n),g=u/h,_=m/h,w=new c(f*l),v=0;for(let x=0;x<f;x++){let b=g+x*_;for(let T=0;T<l;T++)w[v++]=p[b+T]}return w}function kc(e,t,r){let o=e.accessors[r],s=o.sparse,i=o.componentType,n=Kr[i],a=Bi[o.type],c=o.count*a,l=new n(c);if(o.bufferView!==void 0){let p=e.bufferViews[o.bufferView],g=(p.byteOffset??0)+(o.byteOffset??0);l.set(new n(t[p.buffer],g,c))}let u=e.bufferViews[s.indices.bufferView],h=Kr[s.indices.componentType],d=new h(t[u.buffer],(u.byteOffset??0)+(s.indices.byteOffset??0),s.count),m=e.bufferViews[s.values.bufferView],f=new n(t[m.buffer],(m.byteOffset??0)+(s.values.byteOffset??0),s.count*a);if(a===3)for(let p=0;p<s.count;p++){let g=d[p]*3,_=p*3;l[g]=f[_],l[g+1]=f[_+1],l[g+2]=f[_+2]}else for(let p=0;p<s.count;p++){let g=d[p]*a,_=p*a;for(let w=0;w<a;w++)l[g+w]=f[_+w]}return l}var Oc={translation:lr,rotation:bi,scale:lr},Vc={translation:"position",rotation:"quaternion",scale:"scale",weights:"weights"};function Ri(e,t,r){e.animations&&e.animations.forEach((o,s)=>{let i=[];o.channels.forEach(a=>{let c=o.samplers[a.sampler],l=a.target,u=Uc(l,c,e,t);u&&i.push(u)});let n=o.name||`anim_${s}`;r.animations[n]=new oi({label:n,tracks:i})})}function Mi(e,t,r){let o=Re(e,t,r);if(o instanceof Float32Array)return o;let s=e.accessors[r],i=o,n=new Float32Array(i.length);if(s.normalized===!0){let a=pr[s.componentType]??1;if(s.componentType===5120||s.componentType===5122)for(let c=0;c<i.length;c++){let l=i[c]*a;n[c]=l<-1?-1:l}else for(let c=0;c<i.length;c++)n[c]=i[c]*a}else n.set(i);return n}function Uc(e,t,r,o){let s=Mi(r,o,t.input),i=Mi(r,o,t.output),n=`${e.node.toString()}.${Vc[e.path]??e.path}`,a=t.interpolation??"LINEAR";if(e.path==="weights"){let c=s.length>0?i.length/s.length:1,l=a==="CUBICSPLINE"?c/3:c;return new ft({label:n,times:s,values:i,interpolation:a,valueSize:l})}return new(Oc[e.path]??lr)({label:n,times:s,values:i,interpolation:a})}function Ai(e,t){if(!e.cameras){t.cameras=[];return}t.cameras=e.cameras.map(r=>{if(r.type==="perspective"){let s=r.perspective;return{fov:s.yfov*Kt,near:s.znear,far:s.zfar,mode:0}}let o=r.orthographic;return{orthographicSize:o.xmag,near:o.znear,far:o.zfar,mode:1}})}var $e={name:"alphaMask",bindings:{material:{alphaCutoff:"f32"}},gpu:{fragment:{material:`
  if (alpha < material.alphaCutoff) {
    discard;
  }
  alpha = 1.0;
`}},gl:{fragment:{material:`
  if (alpha < material.alphaCutoff) discard;
  alpha = 1.0;
`}}};var it={name:"uvTransform",bindings:{material:{uvOffset:"vec2<f32>",uvTransformRow0:"vec4<f32>"}},gpu:{vertex:{end:`
  let m = material.uvTransformRow0;
  uv = vec2<f32>(m.x * uv.x + m.y * uv.y,
                 m.z * uv.x + m.w * uv.y) + material.uvOffset;
`}},gl:{vertex:{end:`
  vec4 m = material.uvTransformRow0;
  uv = vec2(m.x * uv.x + m.y * uv.y,
            m.z * uv.x + m.w * uv.y) + material.uvOffset;
`}}};var Wr={name:"flatMaterial",textures:["baseColor"],bindings:{material:{baseColor:"vec4<f32>",displayBaseColor:"vec4<f32>",alphaCutoff:"f32"}},gpu:{fragment:{material:`
  var baseColor = inputTint(material.baseColor, material.displayBaseColor);

  let baseTex = sampleBaseColor(input.vUV);
  baseColor *= vec4<f32>(decodeColor(baseTex.rgb / max(baseTex.a, 0.001)), baseTex.a);

  albedo *= baseColor.rgb;
  alpha *= baseColor.a;
`}},gl:{fragment:{material:`
  vec4 baseColor = inputTint(material.baseColor, material.displayBaseColor);

  vec4 baseTex = sampleBaseColor(vUV);
  baseColor *= vec4(decodeColor(baseTex.rgb / max(baseTex.a, 0.001)), baseTex.a);

  albedo *= baseColor.rgb;
  alpha *= baseColor.a;
`}}};var Rt=class extends Ie{colorSpace="display";lit=!1;constructor(e={}){super(e),this._descriptor=new tr({});let t=[Wr,it,...this.extraBits];this._deriveLayoutFromBits(t,{baseColor:e.baseColorTexture,...e.textures})}getPrimaryDescriptor(e){if(!this._variantDirty)return this._descriptor;let t=[Wr,it];for(let r=0;r<this.extraBits.length;r++)t.push(this.extraBits[r]);return this._alphaMode==="mask"&&t.push($e),this._descriptor.update({bitsGpu:t,bitsGl:t}),this._variantDirty=!1,this._descriptor}};var Fi={name:"emissive",textures:["emissive"],bindings:{material:{emissive:"vec3<f32>",emissiveStrength:"f32"}},gpu:{fragment:{material:`
  emissive = material.emissive * material.emissiveStrength;
  let emissiveTex = sampleEmissive(input.vUV).rgb;
  emissive *= pow(emissiveTex, vec3<f32>(2.2));
`}},gl:{fragment:{material:`
  emissive = material.emissive * material.emissiveStrength;
  vec3 emissiveTex = sampleEmissive(vUV).rgb;
  emissive *= pow(emissiveTex, vec3(2.2));
`}}};function Ae(e){let t=Object.entries(e),r=t.filter(([,s])=>s.kind==="colour");class o{_material;_data;_colours=Object.create(null);_tints=Object.create(null);constructor(i){this._material=i,this._data=i.data;for(let[n,a]of r){let c=this._data[a.field].subarray(0,3);this._colours[n]=c,this._tints[n]=oe.shared.setValue([Ke(c[0]),Ke(c[1]),Ke(c[2])]).toNumber()}}}for(let[s,i]of t){let n;switch(i.kind){case"lane":{let{field:a,lane:c}=i;n={get(){return this._data[a][c]},set(l){let u=this._data[a];u[c]!==Math.fround(l)&&(u[c]=l,this._material.update())}};break}case"scalar":{let{field:a}=i;n={get(){return this._data[a]},set(c){this._data[a]=c}};break}case"colour":n={get(){return this._tints[s]},set(a){let c=oe.shared.setValue(a);this._tints[s]=c.toNumber(),We(this._colours[s],0,c),this._material.update()}};break;case"texture":{let{slot:a}=i;n={get(){return this._material.textures[a]}},i.readonly||(n.set=function(c){this._material.textures[a]=c});break}}n.enumerable=!0,n.configurable=!1,Object.defineProperty(o.prototype,s,n)}return o}function je(e){let t={};for(let r of Object.keys(Object.getPrototypeOf(e)))t[r]=e[r];return t}var Li=Ae({color:{kind:"colour",field:"emissive"},strength:{kind:"scalar",field:"emissiveStrength"},texture:{kind:"texture",slot:"emissive"}});var Ei="normalize(select(-input.vNormal, input.vNormal, input.frontFacing))",ki="normalize(gl_FrontFacing ? vNormal : -vNormal)";function Oi(e){let t=e?`
  let ccTangentNormal = sampleClearcoatNormal(input.vUV).rgb * 2.0 - 1.0;
  let ccScaledNormal = vec3<f32>(
    ccTangentNormal.xy * material.clearcoatParams.z,
    ccTangentNormal.z,
  );
  let ccTBN = calculateTBN(${Ei}, input.vPosition, input.vUV);
  let ccNormal = normalize(ccTBN * ccScaledNormal);
`:`
  let ccNormal = ${Ei};
`,r=e?`
  vec3 ccTangentNormal = sampleClearcoatNormal(vUV).rgb * 2.0 - 1.0;
  vec3 ccScaledNormal = vec3(ccTangentNormal.xy * material.clearcoatParams.z, ccTangentNormal.z);
  mat3 ccTBN = calculateTBN(${ki}, vPosition, vUV);
  vec3 ccNormal = normalize(ccTBN * ccScaledNormal);
`:`
  vec3 ccNormal = ${ki};
`;return{name:e?"clearcoat:normalMap":"clearcoat",requires:e?[Be,_s]:[Be],textures:e?["clearcoat","clearcoatRoughness","clearcoatNormal"]:["clearcoat","clearcoatRoughness"],bindings:{material:{clearcoatParams:"vec4<f32>"}},gpu:{header:`const CLEARCOAT_F0: f32 = 0.04;
`,fragment:{lobePreLighting:`
  let ccFactor = material.clearcoatParams.x * sampleClearcoat(input.vUV).r;
  let ccRoughnessRaw = material.clearcoatParams.y * sampleClearcoatRoughness(input.vUV).g;
  let ccRoughnessIBL = clamp(ccRoughnessRaw, 0.0, 1.0);
  let ccRoughness = min(max(ccRoughnessIBL, 0.04) + geometricRoughness, 1.0);
${t}
  let ccA = ccRoughness * ccRoughness;
  let ccA2 = ccA * ccA;
  let ccA2InvPi = ccA2 * INV_PI;
  let ccOneMinusA = 1.0 - ccA;
  let ccNDotV = max(dot(ccNormal, viewDir), 0.0);
  let ccVisV = ccNDotV * ccOneMinusA + ccA;

  var clearcoatLight = vec3<f32>(0.0);
`,lobePerLight:`
    {
      let ccHalfVector = normalize(viewDir + lightDir);
      let ccNDotL = max(dot(ccNormal, lightDir), 0.0);
      if (ccNDotL > 0.0) {
        let ccNDotH = max(dot(ccNormal, ccHalfVector), 0.0);
        let ccDDenom = (ccNDotH * ccNDotH * (ccA2 - 1.0) + 1.0);
        let ccD = ccA2InvPi / (ccDDenom * ccDDenom);
        let ccVis = 0.5 / (ccNDotL * ccVisV + ccNDotV * (ccNDotL * ccOneMinusA + ccA));
        let ccHDotV = max(dot(ccHalfVector, viewDir), 0.0);
        let ccFc5 = exp2((-5.55473 * ccHDotV - 6.98316) * ccHDotV);
        let ccF = CLEARCOAT_F0 + (1.0 - CLEARCOAT_F0) * ccFc5;
        clearcoatLight += ccD * ccF * ccVis * light.color * attenuation * ccNDotL * shadow;
      }
    }
`,lobePostLighting:`
  let ccFcv5 = exp2((-5.55473 * ccNDotV - 6.98316) * ccNDotV);

  let ccR = reflect(-viewDir, ccNormal);
  let ccPrefiltered = sampleEnvironment(ccR, ccRoughnessIBL);
  let ccBrdf = textureSampleLevel(uBrdfLutTexture, uBrdfLutSampler, vec2<f32>(ccNDotV, ccRoughnessIBL), 0.0).rg;
  let clearcoatIBL = ccPrefiltered * (CLEARCOAT_F0 * ccBrdf.x + ccBrdf.y);

  let ccFv = CLEARCOAT_F0 + (1.0 - CLEARCOAT_F0) * ccFcv5;
  let ccAttenuation = 1.0 - ccFactor * ccFv;
  finalColor = finalColor * ccAttenuation + (clearcoatLight + clearcoatIBL) * ccFactor;
`}},gl:{fragment:{header:`
#define CLEARCOAT_F0 0.04
`,lobePreLighting:`
  float ccFactor = material.clearcoatParams.x * sampleClearcoat(vUV).r;
  float ccRoughnessRaw = material.clearcoatParams.y * sampleClearcoatRoughness(vUV).g;
  float ccRoughnessIBL = clamp(ccRoughnessRaw, 0.0, 1.0);
  float ccRoughness = min(max(ccRoughnessIBL, 0.04) + geometricRoughness, 1.0);
${r}
  float ccA = ccRoughness * ccRoughness;
  float ccA2 = ccA * ccA;
  float ccA2InvPi = ccA2 * INV_PI;
  float ccOneMinusA = 1.0 - ccA;
  float ccNDotV = max(dot(ccNormal, viewDir), 0.0);
  float ccVisV = ccNDotV * ccOneMinusA + ccA;

  vec3 clearcoatLight = vec3(0.0);
`,lobePerLight:`
    {
      vec3 ccHalfVector = normalize(viewDir + lightDir);
      float ccNDotL = max(dot(ccNormal, lightDir), 0.0);
      if (ccNDotL > 0.0) {
        float ccNDotH = max(dot(ccNormal, ccHalfVector), 0.0);
        float ccDDenom = (ccNDotH * ccNDotH * (ccA2 - 1.0) + 1.0);
        float ccD = ccA2InvPi / (ccDDenom * ccDDenom);
        float ccVis = 0.5 / (ccNDotL * ccVisV + ccNDotV * (ccNDotL * ccOneMinusA + ccA));
        float ccHDotV = max(dot(ccHalfVector, viewDir), 0.0);
        float ccFc5 = exp2((-5.55473 * ccHDotV - 6.98316) * ccHDotV);
        float ccF = CLEARCOAT_F0 + (1.0 - CLEARCOAT_F0) * ccFc5;
        clearcoatLight += ccD * ccF * ccVis * light.color * attenuation * ccNDotL * shadow;
      }
    }
`,lobePostLighting:`
  float ccFcv5 = exp2((-5.55473 * ccNDotV - 6.98316) * ccNDotV);

  vec3 ccR = reflect(-viewDir, ccNormal);
  vec3 ccPrefiltered = sampleEnvironment(ccR, ccRoughnessIBL);
  vec2 ccBrdf = texture(uBrdfLutTexture, vec2(ccNDotV, ccRoughnessIBL)).rg;
  vec3 clearcoatIBL = ccPrefiltered * (CLEARCOAT_F0 * ccBrdf.x + ccBrdf.y);

  float ccFv = CLEARCOAT_F0 + (1.0 - CLEARCOAT_F0) * ccFcv5;
  float ccAttenuation = 1.0 - ccFactor * ccFv;
  finalColor = finalColor * ccAttenuation + (clearcoatLight + clearcoatIBL) * ccFactor;
`}}}}var Vi=Oi(!1),Ui=Oi(!0);var $r={name:"ibl",bindings:{global:{uBrdfLutTexture:"texture_2d<f32>"}},gpu:{fragment:{lighting:`
  {
    let NdotV_ibl = max(dot(normal, viewDir), 0.0);
    let R_ibl = reflect(-viewDir, specularNormal);

    let radiance = sampleEnvironment(R_ibl, roughness);
    let irradiance = sampleEnvironment(normal, 1.0);

    let f_ab = textureSampleLevel(uBrdfLutTexture, uBrdfLutSampler, vec2<f32>(NdotV_ibl, roughness), 0.0).rg;

    let Fr = max(vec3<f32>(f90 - f90 * roughness), fresnelF0) - fresnelF0;
    let k_S = fresnelF0 + Fr * exp2((-5.55473 * NdotV_ibl - 6.98316) * NdotV_ibl);
    let FssEss = k_S * f_ab.x + f90 * f_ab.y;

    let Ems = 1.0 - (f_ab.x + f_ab.y);
    let F_avg = fresnelF0 + (f90 - fresnelF0) / 21.0;
    let Fms = FssEss * F_avg / (1.0 - F_avg * Ems + 1e-5);
    let FmsEms = Fms * Ems;

    let k_D = albedo * (1.0 - FssEss - FmsEms) * (1.0 - metallic);

    ambient += FssEss * radiance + (FmsEms + k_D) * irradiance;
  }
`}},gl:{fragment:{lighting:`
  {
    float NdotV_ibl = max(dot(normal, viewDir), 0.0);
    vec3 R_ibl = reflect(-viewDir, specularNormal);

    vec3 radiance = sampleEnvironment(R_ibl, roughness);
    vec3 irradiance = sampleEnvironment(normal, 1.0);

    vec2 f_ab = texture(uBrdfLutTexture, vec2(NdotV_ibl, roughness)).rg;

    vec3 Fr = max(vec3(f90 - f90 * roughness), fresnelF0) - fresnelF0;
    vec3 k_S = fresnelF0 + Fr * exp2((-5.55473 * NdotV_ibl - 6.98316) * NdotV_ibl);
    vec3 FssEss = k_S * f_ab.x + f90 * f_ab.y;

    float Ems = 1.0 - (f_ab.x + f_ab.y);
    vec3 F_avg = fresnelF0 + (f90 - fresnelF0) / 21.0;
    vec3 Fms = FssEss * F_avg / (1.0 - F_avg * Ems + 1e-5);
    vec3 FmsEms = Fms * Ems;

    vec3 k_D = albedo * (1.0 - FssEss - FmsEms) * (1.0 - metallic);

    ambient += FssEss * radiance + (FmsEms + k_D) * irradiance;
  }
`}}};var Gi={name:"iridescence",requires:[Be],textures:["iridescence"],bindings:{material:{transmissionVolume:"vec4<f32>",attenuationColorIrid:"vec4<f32>",iridescenceThickness:"f32",iridescenceThicknessMinimum:"f32"}},gpu:{header:`
const XYZ_TO_REC709 = mat3x3<f32>(
   3.2404542, -0.9692660,  0.0556434,
  -1.5371385,  1.8760108, -0.2040259,
  -0.4985314,  0.0415560,  1.0572252,
);

fn evalSensitivity(OPD: f32, shift: vec3<f32>) -> vec3<f32> {
  let phase = 2.0 * PI * OPD * 1e-9;
  let val = vec3<f32>(5.4856e-13, 4.4201e-13, 5.2481e-13);
  let pos = vec3<f32>(1.6810e+06, 1.7953e+06, 2.2084e+06);
  let vr  = vec3<f32>(4.3278e+09, 9.3046e+09, 6.6121e+09);
  var xyz = val * sqrt(2.0 * PI * vr) * cos(pos * phase + shift) * exp(-vr * phase * phase);
  xyz.x += 9.7470e-14 * sqrt(2.0 * PI * 4.5282e+09) * cos(2.2399e+06 * phase + shift.x) * exp(-4.5282e+09 * phase * phase);
  xyz /= 1.0685e-7;
  let srgb = XYZ_TO_REC709 * xyz;
  return srgb;
}

fn IorToFresnel0(transmittedIor: f32, incidentIor: f32) -> f32 {
  let r = (transmittedIor - incidentIor) / (transmittedIor + incidentIor);
  return r * r;
}

fn IorToFresnel0v(transmittedIor: vec3<f32>, incidentIor: f32) -> vec3<f32> {
  let r = (transmittedIor - vec3(incidentIor)) / (transmittedIor + vec3(incidentIor));
  return r * r;
}

fn Fresnel0ToIorV(f0: vec3<f32>) -> vec3<f32> {
  let sqrtF0 = sqrt(clamp(f0, vec3(0.0), vec3(0.9999)));
  return (vec3(1.0) + sqrtF0) / (vec3(1.0) - sqrtF0);
}

fn F_Schlick_scalar(f0: f32, f90: f32, VdotH: f32) -> f32 {
  let fc5 = exp2((-5.55473 * VdotH - 6.98316) * VdotH);
  return f0 + (f90 - f0) * fc5;
}

fn F_Schlick_v(f0: vec3<f32>, f90: f32, VdotH: f32) -> vec3<f32> {
  let fc5 = exp2((-5.55473 * VdotH - 6.98316) * VdotH);
  return f0 + (vec3(f90) - f0) * fc5;
}

fn evalIridescence(outsideIor: f32, iridescenceIor: f32, cosTheta: f32,
                    thinFilmThickness: f32, baseF0: vec3<f32>) -> vec3<f32> {
  let iridIor = mix(outsideIor, iridescenceIor, smoothstep(0.0, 0.03, thinFilmThickness));

  let sinTheta2Sq = (outsideIor * outsideIor) / (iridIor * iridIor)
                     * (1.0 - cosTheta * cosTheta);
  let cosTheta2Sq = 1.0 - sinTheta2Sq;
  if (cosTheta2Sq < 0.0) { return vec3<f32>(1.0); }
  let cosTheta2 = sqrt(cosTheta2Sq);

  let R12 = IorToFresnel0(iridIor, outsideIor);
  let R12s = F_Schlick_scalar(R12, 1.0, cosTheta);
  let T121 = 1.0 - R12s;
  var phi12: f32 = 0.0;
  if (iridIor < outsideIor) { phi12 = PI; }
  let phi21 = PI - phi12;

  let baseIor = Fresnel0ToIorV(baseF0);
  let R23 = IorToFresnel0v(baseIor, iridIor);
  let R23s = F_Schlick_v(R23, 1.0, cosTheta2);
  var phi23 = vec3<f32>(0.0);
  if (baseIor.x < iridIor) { phi23.x = PI; }
  if (baseIor.y < iridIor) { phi23.y = PI; }
  if (baseIor.z < iridIor) { phi23.z = PI; }

  let OPD = 2.0 * iridIor * thinFilmThickness * cosTheta2;
  let phi = vec3<f32>(phi21) + phi23;

  let R123 = clamp(R12s * R23s, vec3(1e-5), vec3(0.9999));
  let r123 = sqrt(R123);
  let Rs = (T121 * T121 * R23s) / (vec3(1.0) - R123);

  var I = vec3<f32>(R12s) + Rs;

  var Cm = Rs - vec3<f32>(T121);
  for (var m: i32 = 1; m <= 2; m = m + 1) {
    Cm *= r123;
    let mf = f32(m);
    let Sm = 2.0 * evalSensitivity(mf * OPD, mf * phi);
    I = I + Cm * Sm;
  }

  return max(I, vec3(0.0));
}
`,fragment:{material:`
  {
    let iridTex = sampleIridescence(input.vUV);
    let iridescenceFactor = material.transmissionVolume.w * iridTex.r;
    let iridescenceIor = material.attenuationColorIrid.w;
    let iridThickness = mix(
      material.iridescenceThicknessMinimum,
      material.iridescenceThickness,
      iridTex.g,
    );
    let iridNdotV = max(dot(normal, viewDir), 0.001);
    let iridF = evalIridescence(1.0, iridescenceIor, iridNdotV, iridThickness, fresnelF0);
    fresnelF0 = mix(fresnelF0, iridF, iridescenceFactor);
  }
`}},gl:{header:`
const mat3 XYZ_TO_REC709 = mat3(
   3.2404542, -0.9692660,  0.0556434,
  -1.5371385,  1.8760108, -0.2040259,
  -0.4985314,  0.0415560,  1.0572252
);

vec3 evalSensitivity(float OPD, vec3 shift) {
  float phase = 2.0 * PI * OPD * 1e-9;
  vec3 val = vec3(5.4856e-13, 4.4201e-13, 5.2481e-13);
  vec3 pos = vec3(1.6810e+06, 1.7953e+06, 2.2084e+06);
  vec3 vr  = vec3(4.3278e+09, 9.3046e+09, 6.6121e+09);
  vec3 xyz = val * sqrt(2.0 * PI * vr) * cos(pos * phase + shift) * exp(-vr * phase * phase);
  xyz.x += 9.7470e-14 * sqrt(2.0 * PI * 4.5282e+09) * cos(2.2399e+06 * phase + shift.x) * exp(-4.5282e+09 * phase * phase);
  xyz /= 1.0685e-7;
  vec3 srgb = XYZ_TO_REC709 * xyz;
  return srgb;
}

float IorToFresnel0(float transmittedIor, float incidentIor) {
  float r = (transmittedIor - incidentIor) / (transmittedIor + incidentIor);
  return r * r;
}

vec3 IorToFresnel0v(vec3 transmittedIor, float incidentIor) {
  vec3 r = (transmittedIor - vec3(incidentIor)) / (transmittedIor + vec3(incidentIor));
  return r * r;
}

vec3 Fresnel0ToIorV(vec3 f0) {
  vec3 sqrtF0 = sqrt(clamp(f0, 0.0, 0.9999));
  return (vec3(1.0) + sqrtF0) / (vec3(1.0) - sqrtF0);
}

float F_Schlick_scalar(float f0, float f90, float VdotH) {
  float fc5 = exp2((-5.55473 * VdotH - 6.98316) * VdotH);
  return f0 + (f90 - f0) * fc5;
}

vec3 F_Schlick_v(vec3 f0, float f90, float VdotH) {
  float fc5 = exp2((-5.55473 * VdotH - 6.98316) * VdotH);
  return f0 + (vec3(f90) - f0) * fc5;
}

vec3 evalIridescence(float outsideIor, float iridescenceIor, float cosTheta,
                      float thinFilmThickness, vec3 baseF0) {
  float iridIor = mix(outsideIor, iridescenceIor, smoothstep(0.0, 0.03, thinFilmThickness));

  float sinTheta2Sq = (outsideIor * outsideIor) / (iridIor * iridIor)
                       * (1.0 - cosTheta * cosTheta);
  float cosTheta2Sq = 1.0 - sinTheta2Sq;
  if (cosTheta2Sq < 0.0) { return vec3(1.0); }
  float cosTheta2 = sqrt(cosTheta2Sq);

  float R12 = IorToFresnel0(iridIor, outsideIor);
  float R12s = F_Schlick_scalar(R12, 1.0, cosTheta);
  float T121 = 1.0 - R12s;
  float phi12 = 0.0;
  if (iridIor < outsideIor) { phi12 = PI; }
  float phi21 = PI - phi12;

  vec3 baseIor = Fresnel0ToIorV(baseF0);
  vec3 R23 = IorToFresnel0v(baseIor, iridIor);
  vec3 R23s = F_Schlick_v(R23, 1.0, cosTheta2);
  vec3 phi23 = vec3(0.0);
  if (baseIor.x < iridIor) phi23.x = PI;
  if (baseIor.y < iridIor) phi23.y = PI;
  if (baseIor.z < iridIor) phi23.z = PI;

  float OPD = 2.0 * iridIor * thinFilmThickness * cosTheta2;
  vec3 phi = vec3(phi21) + phi23;

  vec3 R123 = clamp(R12s * R23s, 1e-5, 0.9999);
  vec3 r123 = sqrt(R123);
  vec3 Rs = (T121 * T121 * R23s) / (vec3(1.0) - R123);

  vec3 I = vec3(R12s) + Rs;

  vec3 Cm = Rs - vec3(T121);
  for (int m = 1; m <= 2; m++) {
    Cm *= r123;
    float mf = float(m);
    vec3 Sm = 2.0 * evalSensitivity(mf * OPD, mf * phi);
    I += Cm * Sm;
  }

  return max(I, vec3(0.0));
}
`,fragment:{material:`
  {
    vec4 iridTex = sampleIridescence(vUV);
    float iridescenceFactor = material.transmissionVolume.w * iridTex.r;
    float iridescenceIor = material.attenuationColorIrid.w;
    float iridThickness = mix(
      material.iridescenceThicknessMinimum,
      material.iridescenceThickness,
      iridTex.g
    );

    float iridNdotV = max(dot(normal, viewDir), 0.001);
    vec3 iridF = evalIridescence(1.0, iridescenceIor, iridNdotV, iridThickness, fresnelF0);
    fresnelF0 = mix(fresnelF0, iridF, iridescenceFactor);
  }
`}}};var Gc=`
#ifndef PIXIJS_3D_GET_LIGHT_DEFINED
#define PIXIJS_3D_GET_LIGHT_DEFINED
Light getLight(int index) {
  int offset = index * 4;
  vec4 d0 = uLightData[offset + 0];
  vec4 d1 = uLightData[offset + 1];
  vec4 d2 = uLightData[offset + 2];
  vec4 d3 = uLightData[offset + 3];

  Light l;
  l.position = d0.xyz;
  l.type = d0.w;
  l.color = d1.xyz;
  l.rangeSq = d1.w;
  l.direction = d2.xyz;
  l.coneCos = d2.w;
  l.innerConeCos = d3.x;
  l.shadowDataIndex = d3.y;
  l.radiusPow4 = d3.w;
  return l;
}
#endif
`;function gr(e){let t=`
{
${e.preLighting?.gpu??""}
{{fragmentLobePreLighting}}

  let lightTile = clamp(
    vec2<i32>(input.position.xy * camera.uLightTileTransform.xy + camera.uLightTileTransform.zw),
    vec2<i32>(0),
    vec2<i32>(15, 8)
  );
  let lightTileIndex = lightTile.y * 16 + lightTile.x;
  let lightDepthIndex = i32(clamp(
    dot(camera.uLightDepthPlane, vec4<f32>(input.vPosition, 1.0)), 0.0, 31.0
  ));
  var lightMask = u32(camera.uLightTiles[lightTileIndex >> 2][lightTileIndex & 3]) &
    u32(camera.uLightDepthMasks[lightDepthIndex >> 2][lightDepthIndex & 3]);

  for (var n: i32 = 0; n < 32; n++) {
    if (lightMask == 0u) { break; }
    let i = i32(firstTrailingBit(lightMask));
    lightMask &= lightMask - 1u;

    let lightOffset = i * 4;
    let light0 = global.uLightData[lightOffset];
    let light1 = global.uLightData[lightOffset + 1];
    let light2 = global.uLightData[lightOffset + 2];
    let light3 = global.uLightData[lightOffset + 3];
    let light = Light(light0.xyz, light0.w, light1.xyz, light1.w, light2.xyz, light2.w, light3.x, light3.y, light3.z, light3.w);

    var lightDir: vec3<f32>;
    var attenuation: f32 = 1.0;

    if (light.kind == LIGHT_DIRECTIONAL) {
      lightDir = -light.direction;
    } else {
      let toLight = light.position - input.vPosition;
      let distanceSq = dot(toLight, toLight);

      if (light.rangeSq > 0.0) {
        if (distanceSq >= light.rangeSq) { continue; }

        let distRatio = distanceSq / light.rangeSq;
        let windowFalloff = saturate(1.0 - distRatio * distRatio);
        attenuation = windowFalloff * windowFalloff * inverseSqrt(distanceSq * distanceSq + light.radiusPow4);
      } else {
        attenuation = inverseSqrt(distanceSq * distanceSq + light.radiusPow4);
      }

      lightDir = toLight * inverseSqrt(distanceSq);

      if (light.kind == LIGHT_SPOT) {
        let spotCos = dot(-lightDir, light.direction);
        let spotAtten = saturate((spotCos - light.coneCos) / max(light.innerConeCos - light.coneCos, 1e-6));
        attenuation *= spotAtten * spotAtten;
      }
    }

    if (attenuation <= 0.0) { continue; }

    let nDotL = max(dot(normal, lightDir), 0.0);
    if (nDotL <= 0.0) { continue; }

    let shadow = calculateShadow(light.shadowDataIndex, light.cascadeCount, input.vPosition, normal, nDotL);

${e.perLight.gpu??""}
{{fragmentLobePerLight}}
  }

${e.postLighting?.gpu??""}
{{fragmentLobePostLighting}}
}
`,r=`
{
${e.preLighting?.gl??""}
{{lobePreLighting}}

  ivec2 lightTile = clamp(
    ivec2(gl_FragCoord.xy * uLightTileTransform.xy + uLightTileTransform.zw),
    ivec2(0),
    ivec2(15, 8)
  );
  int lightTileIndex = lightTile.y * 16 + lightTile.x;
  int lightDepthIndex = int(clamp(
    dot(uLightDepthPlane, vec4(vPosition, 1.0)), 0.0, 31.0
  ));
  uint lightMask = uint(uLightTiles[lightTileIndex >> 2][lightTileIndex & 3]) &
    uint(uLightDepthMasks[lightDepthIndex >> 2][lightDepthIndex & 3]);

  for (int n = 0; n < 32; n++) {
    if (lightMask == 0u) break;
    uint lowestBit = lightMask & (0u - lightMask);
    int i = int(floatBitsToUint(float(lowestBit)) >> 23u) - 127;
    lightMask &= lightMask - 1u;

    Light light = getLight(i);

    vec3 lightDir;
    float attenuation = 1.0;

    if (light.type == LIGHT_DIRECTIONAL) {
      lightDir = -light.direction;
    } else {
      vec3 toLight = light.position - vPosition;
      float distanceSq = dot(toLight, toLight);

      if (light.rangeSq > 0.0) {
        if (distanceSq >= light.rangeSq) continue;

        float distRatio = distanceSq / light.rangeSq;
        float windowFalloff = clamp(1.0 - distRatio * distRatio, 0.0, 1.0);
        attenuation = windowFalloff * windowFalloff * inversesqrt(distanceSq * distanceSq + light.radiusPow4);
      } else {
        attenuation = inversesqrt(distanceSq * distanceSq + light.radiusPow4);
      }

      lightDir = toLight * inversesqrt(distanceSq);

      if (light.type == LIGHT_SPOT) {
        float spotCos = dot(-lightDir, light.direction);
        float spotAtten = clamp((spotCos - light.coneCos) / max(light.innerConeCos - light.coneCos, 1e-6), 0.0, 1.0);
        attenuation *= spotAtten * spotAtten;
      }
    }

    if (attenuation <= 0.0) continue;

    float nDotL = max(dot(normal, lightDir), 0.0);
    if (nDotL <= 0.0) continue;

    float shadow = calculateShadow(light, vPosition, normal, nDotL);

${e.perLight.gl??""}
{{lobePerLight}}
  }

${e.postLighting?.gl??""}
{{lobePostLighting}}
}
`;return{name:e.name,requires:e.requires,structs:e.structs,bindings:e.bindings,textures:e.textures,gpu:{header:e.header?.gpu,fragment:{lighting:t}},gl:{header:`${Gc}
${e.header?.gl??""}`,fragment:{lighting:r}}}}var jr=gr({name:"pbrLighting",requires:[Be],preLighting:{gpu:`
  directLight = vec3<f32>(0.0);

  ambient += global.uGlobalLightParams.xyz * albedo * (1.0 - metallic) * INV_PI;

  let nDotV = max(dot(normal, viewDir), 0.0);
  let a = roughness * roughness;
  let a2 = a * a;
  let a2_inv_pi = a2 * INV_PI;
  let oneMinusA = 1.0 - a;
  let visV = nDotV * oneMinusA + a;
  let albedoOverPI = albedo * INV_PI;
`,gl:`
  directLight = vec3(0.0);

  ambient += uGlobalLightParams.xyz * albedo * (1.0 - metallic) * INV_PI;

  float nDotV = max(dot(normal, viewDir), 0.0);
  float a = roughness * roughness;
  float a2 = a * a;
  float a2_inv_pi = a2 * INV_PI;
  float oneMinusA = 1.0 - a;
  float visV = nDotV * oneMinusA + a;
  vec3 albedoOverPI = albedo * INV_PI;
`},perLight:{gpu:`
    let halfVector = normalize(viewDir + lightDir);
    let hDotV = max(dot(halfVector, viewDir), 0.0);

    let nDotH = max(dot(normal, halfVector), 0.0);
    let dDenom = (nDotH * nDotH * (a2 - 1.0) + 1.0);
    let distribution = a2_inv_pi / (dDenom * dDenom);

    let vis = 0.5 / max(nDotL * visV + nDotV * (nDotL * oneMinusA + a), 1e-6);

    let fc5 = exp2((-5.55473 * hDotV - 6.98316) * hDotV);
    let fresnel = fresnelF0 + (vec3<f32>(f90) - fresnelF0) * fc5;

    let specular = distribution * fresnel * vis;
    let diffuseWeight = (vec3<f32>(1.0) - fresnel) * (1.0 - metallic);

    let radiance = light.color * attenuation;
    directLight += (diffuseWeight * albedoOverPI + specular) * radiance * nDotL * shadow;
`,gl:`
    vec3 halfVector = normalize(viewDir + lightDir);
    float hDotV = max(dot(halfVector, viewDir), 0.0);

    float nDotH = max(dot(normal, halfVector), 0.0);
    float dDenom = (nDotH * nDotH * (a2 - 1.0) + 1.0);
    float distribution = a2_inv_pi / (dDenom * dDenom);

    float vis = 0.5 / max(nDotL * visV + nDotV * (nDotL * oneMinusA + a), 1e-6);

    float fc5 = exp2((-5.55473 * hDotV - 6.98316) * hDotV);
    vec3 fresnel = fresnelF0 + (vec3(f90) - fresnelF0) * fc5;

    vec3 specular = distribution * fresnel * vis;
    vec3 diffuseWeight = (vec3(1.0) - fresnel) * (1.0 - metallic);

    vec3 radiance = light.color * attenuation;
    directLight += (diffuseWeight * albedoOverPI + specular) * radiance * nDotL * shadow;
`},postLighting:{gpu:`
  finalColor = (ambient * occlusion) + directLight + emissive;
`,gl:`
  finalColor = (ambient * occlusion) + directLight + emissive;
`}});var _r={name:"pbrMaterial",textures:["baseColor","metallicRoughness","occlusion","normal"],bindings:{material:{baseColor:"vec4<f32>",alphaCutoff:"f32",pbrParams:"vec4<f32>",transmissionVolume:"vec4<f32>",attenuationColorIrid:"vec4<f32>",normalScale:"f32"}},gpu:{fragment:{material:`
  var viewDir: vec3<f32>;
  var metallic: f32 = 0.0;
  var roughness: f32 = 1.0;
  var fresnelF0: vec3<f32>;
  var f90: f32 = 1.0;
  var emissive: vec3<f32> = vec3<f32>(0.0);
  var occlusion: f32 = 1.0;
  var directLight: vec3<f32> = vec3<f32>(0.0);
  var ambient: vec3<f32> = vec3<f32>(0.0);

  var baseColor = material.baseColor;
  metallic = material.pbrParams.x;
  roughness = material.pbrParams.y;
  occlusion = material.pbrParams.z;

  let ior = material.pbrParams.w;
  let iorRatio = (ior - 1.0) / (ior + 1.0);
  fresnelF0 = vec3<f32>(iorRatio * iorRatio);

  var baseTex = sampleBaseColor(input.vUV);
  let baseTexLinear = baseTex.rgb / max(baseTex.a, 0.001);
  baseTex = vec4<f32>(pow(baseTexLinear, vec3<f32>(2.2)), baseTex.a);
  baseColor *= baseTex;

  let mrTex = sampleMetallicRoughness(input.vUV);
  metallic *= mrTex.b;
  roughness *= mrTex.g;

  occlusion *= sampleOcclusion(input.vUV).r;

  let dNdx = abs(dpdx(normal));
  let dNdy = abs(dpdy(normal));
  let dN = max(dNdx, dNdy);
  let geometricRoughness = max(max(dN.x, dN.y), dN.z);
  roughness = clamp(max(roughness, 0.045) + geometricRoughness, 0.0, 1.0);

  albedo *= baseColor.rgb;
  alpha *= baseColor.a;

  viewDir = normalize(camera.uCameraPosition.xyz - input.vPosition);
  fresnelF0 = mix(fresnelF0, albedo, metallic);

  var specularNormal = normal;
`}},gl:{fragment:{material:`
  vec3 viewDir;
  float metallic = 0.0;
  float roughness = 1.0;
  vec3 fresnelF0;
  float f90 = 1.0;
  vec3 emissive = vec3(0.0);
  float occlusion = 1.0;
  vec3 directLight = vec3(0.0);
  vec3 ambient = vec3(0.0);

  vec4 baseColor = material.baseColor;
  metallic = material.pbrParams.x;
  roughness = material.pbrParams.y;
  occlusion = material.pbrParams.z;

  float ior = material.pbrParams.w;
  float iorRatio = (ior - 1.0) / (ior + 1.0);
  fresnelF0 = vec3(iorRatio * iorRatio);

  vec4 baseTex = sampleBaseColor(vUV);
  vec3 baseTexLinear = baseTex.rgb / max(baseTex.a, 0.001);
  baseTex.rgb = pow(baseTexLinear, vec3(2.2));
  baseColor *= baseTex;

  vec4 mrTex = sampleMetallicRoughness(vUV);
  metallic *= mrTex.b;
  roughness *= mrTex.g;

  occlusion *= sampleOcclusion(vUV).r;

  vec3 dNdx = abs(dFdx(normal));
  vec3 dNdy = abs(dFdy(normal));
  vec3 dN = max(dNdx, dNdy);
  float geometricRoughness = max(max(dN.x, dN.y), dN.z);
  roughness = clamp(max(roughness, 0.045) + geometricRoughness, 0.0, 1.0);

  albedo *= baseColor.rgb;
  alpha *= baseColor.a;

  viewDir = normalize(uCameraPosition.xyz - vPosition);
  fresnelF0 = mix(fresnelF0, albedo, metallic);

  vec3 specularNormal = normal;
`}}};var Ni={name:"sheen",requires:[Be],textures:["sheen"],bindings:{material:{sheenParams:"vec4<f32>"}},gpu:{header:`
fn charlieD(charlieScale: f32, invAlphaHalf: f32, NdotH: f32) -> f32 {
  let cos2h = NdotH * NdotH;
  let sin2h = max(1.0 - cos2h, 0.0078125);
  return charlieScale * pow(sin2h, invAlphaHalf);
}

fn ashikhminV(NdotL: f32, NdotV: f32) -> f32 {
  return 1.0 / (4.0 * (NdotL + NdotV - NdotL * NdotV) + 1e-5);
}

fn sheenE(NdotV: f32, sheenRoughness: f32) -> f32 {
  let r = sheenRoughness;
  let a = mix(21.5473, 25.3245, r);
  let b = mix(3.82987, 3.32435, r);
  let c = mix(0.19823, 0.16801, r);
  let d = mix(-1.97760, -1.27393, r);
  let e = mix(-4.32054, -4.85967, r);
  return a / (1.0 + b * pow(NdotV, c)) + d * NdotV + e;
}
`,fragment:{lobePreLighting:`
  let sheenTex = sampleSheen(input.vUV);
  let sheenTexStraight = sheenTex.rgb / max(sheenTex.a, 0.001);
  let sheenTexColor = pow(sheenTexStraight, vec3<f32>(2.2));
  let sheenColor = material.sheenParams.rgb * sheenTexColor;

  let sheenRoughnessIBL = clamp(material.sheenParams.a * sheenTex.a, 0.0, 1.0);
  let sheenRoughness = max(sheenRoughnessIBL, 0.07);
  let sheenAlpha = sheenRoughness * sheenRoughness;
  let sheenInvAlpha = 1.0 / sheenAlpha;
  let sheenInvAlphaHalf = sheenInvAlpha * 0.5;
  let sheenCharlieScale = (2.0 + sheenInvAlpha) * INV_PI * 0.5;
  let sheenMax = max(sheenColor.r, max(sheenColor.g, sheenColor.b));

  var sheenLight = vec3<f32>(0.0);
`,lobePerLight:`
    {
      let shD = charlieD(sheenCharlieScale, sheenInvAlphaHalf, nDotH);
      let shV = ashikhminV(nDotL, nDotV);
      sheenLight += sheenColor * shD * shV * nDotL * light.color * attenuation * shadow;
    }
`,lobePostLighting:`
  let shR = reflect(-viewDir, normal);
  let shPref = sampleEnvironment(shR, sheenRoughnessIBL);
  let shE = clamp(sheenE(nDotV, sheenRoughnessIBL), 0.0, 1.0);
  let sheenIBL = sheenColor * shPref * shE;
  let sheenAlbedoScale = 1.0 - sheenMax * shE;
  finalColor = finalColor * sheenAlbedoScale + sheenLight + sheenIBL;
`}},gl:{fragment:{header:`
float charlieD(float charlieScale, float invAlphaHalf, float NdotH) {
  float cos2h = NdotH * NdotH;
  float sin2h = max(1.0 - cos2h, 0.0078125);
  return charlieScale * pow(sin2h, invAlphaHalf);
}

float ashikhminV(float NdotL, float NdotV) {
  return 1.0 / (4.0 * (NdotL + NdotV - NdotL * NdotV) + 1e-5);
}

float sheenE(float NdotV, float sheenRoughness) {
  float r = sheenRoughness;
  float a = mix(21.5473, 25.3245, r);
  float b = mix(3.82987, 3.32435, r);
  float c = mix(0.19823, 0.16801, r);
  float d = mix(-1.97760, -1.27393, r);
  float e = mix(-4.32054, -4.85967, r);
  return a / (1.0 + b * pow(NdotV, c)) + d * NdotV + e;
}
`,lobePreLighting:`
  vec4 sheenTex = sampleSheen(vUV);
  vec3 sheenTexStraight = sheenTex.rgb / max(sheenTex.a, 0.001);
  vec3 sheenTexColor = pow(sheenTexStraight, vec3(2.2));
  vec3 sheenColor = material.sheenParams.rgb * sheenTexColor;

  float sheenRoughnessIBL = clamp(material.sheenParams.a * sheenTex.a, 0.0, 1.0);
  float sheenRoughness = max(sheenRoughnessIBL, 0.07);
  float sheenAlpha = sheenRoughness * sheenRoughness;
  float sheenInvAlpha = 1.0 / sheenAlpha;
  float sheenInvAlphaHalf = sheenInvAlpha * 0.5;
  float sheenCharlieScale = (2.0 + sheenInvAlpha) * INV_PI * 0.5;
  float sheenMax = max(sheenColor.r, max(sheenColor.g, sheenColor.b));

  vec3 sheenLight = vec3(0.0);
`,lobePerLight:`
    {
      float shD = charlieD(sheenCharlieScale, sheenInvAlphaHalf, nDotH);
      float shV = ashikhminV(nDotL, nDotV);
      sheenLight += sheenColor * shD * shV * nDotL * light.color * attenuation * shadow;
    }
`,lobePostLighting:`
  vec3 shR = reflect(-viewDir, normal);
  vec3 shPref = sampleEnvironment(shR, sheenRoughnessIBL);
  float shE = clamp(sheenE(nDotV, sheenRoughnessIBL), 0.0, 1.0);
  vec3 sheenIBL = sheenColor * shPref * shE;
  float sheenAlbedoScale = 1.0 - sheenMax * shE;
  finalColor = finalColor * sheenAlbedoScale + sheenLight + sheenIBL;
`}}};var zi={name:"specular",textures:["specular"],bindings:{material:{specularParams:"vec4<f32>"}},gpu:{fragment:{material:`
  {
    let specTex = sampleSpecular(input.vUV);
    let specTexStraight = specTex.rgb / max(specTex.a, 0.001);
    let specTexColor = pow(specTexStraight, vec3<f32>(2.2));
    let specColor = material.specularParams.rgb * specTexColor;
    let specFactor = material.specularParams.w * specTex.a;

    let ior = material.pbrParams.w;
    let iorRatio = (ior - 1.0) / (ior + 1.0);
    let iorF0 = vec3<f32>(iorRatio * iorRatio);
    let dielectricF0 = min(iorF0 * specColor, vec3<f32>(1.0)) * specFactor;

    fresnelF0 = mix(dielectricF0, albedo, metallic);
    f90 = mix(specFactor, 1.0, metallic);
  }
`}},gl:{fragment:{material:`
  {
    vec4 specTex = sampleSpecular(vUV);
    vec3 specTexStraight = specTex.rgb / max(specTex.a, 0.001);
    vec3 specTexColor = pow(specTexStraight, vec3(2.2));
    vec3 specColor = material.specularParams.rgb * specTexColor;
    float specFactor = material.specularParams.w * specTex.a;

    float ior = material.pbrParams.w;
    float iorRatio = (ior - 1.0) / (ior + 1.0);
    vec3 iorF0 = vec3(iorRatio * iorRatio);
    vec3 dielectricF0 = min(iorF0 * specColor, vec3(1.0)) * specFactor;

    fresnelF0 = mix(dielectricF0, albedo, metallic);
    f90 = mix(specFactor, 1.0, metallic);
  }
`}}};var Hi={name:"screenSpaceFuncs",gpu:{header:`
fn screenUVFromWorld(worldPos: vec3<f32>) -> vec2<f32> {
  let clip = camera.uViewProjectionMatrix * vec4<f32>(worldPos, 1.0);
  let ndc = clip.xy / clip.w;
  let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 1.0 - (ndc.y * 0.5 + 0.5)) * camera.uViewportUVScale;
  return clamp(uv, vec2<f32>(0.0), camera.uViewportUVScale);
}

fn sampleScreenCopy(tex: texture_2d<f32>, samp: sampler, worldPos: vec3<f32>, lod: f32) -> vec4<f32> {
  let texDims = vec2<f32>(textureDimensions(tex));
  let inset = min(exp2(lod) * 0.5 / texDims, camera.uViewportUVScale * 0.5);
  let uv = clamp(screenUVFromWorld(worldPos), inset, camera.uViewportUVScale - inset);
  return textureSampleLevel(tex, samp, uv, lod);
}
`},gl:{header:`
vec2 screenUVFromWorld(vec3 worldPos) {
  vec4 clip = uViewProjectionMatrix * vec4(worldPos, 1.0);
  vec2 uv = (clip.xy / clip.w * 0.5 + 0.5) * uViewportUVScale;
  return clamp(uv, vec2(0.0), uViewportUVScale);
}

vec4 sampleScreenCopy(sampler2D tex, vec3 worldPos, float lod) {
  vec2 texDims = vec2(textureSize(tex, 0));
  vec2 inset = min(exp2(lod) * 0.5 / texDims, uViewportUVScale * 0.5);
  vec2 uv = clamp(screenUVFromWorld(worldPos), inset, uViewportUVScale - inset);
  return textureLod(tex, uv, lod);
}
`}};var qi={name:"transmission",requires:[Hi],textures:["transmission","thickness"],interStage:{vModelScale:"vec3<f32>"},bindings:{material:{pbrParams:"vec4<f32>",transmissionVolume:"vec4<f32>",attenuationColorIrid:"vec4<f32>"}},gpu:{vertex:{end:`
  output.vModelScale = vec3<f32>(
    length(modelMatrix[0].xyz),
    length(modelMatrix[1].xyz),
    length(modelMatrix[2].xyz)
  );
`},fragment:{material:`
  {
    let transmissionFactor = material.transmissionVolume.x;
    let thicknessFactor = material.transmissionVolume.y;
    let ior = material.pbrParams.w;

    let txFactor = transmissionFactor * sampleTransmission(input.vUV).r;
    let thickness = thicknessFactor * sampleThickness(input.vUV).g;

    let colorTexDims = vec2<f32>(textureDimensions(uOpaqueColorTexture));

    let refractedDir = refract(-viewDir, normal, 1.0 / ior);
    let transmissionRay = normalize(refractedDir) * thickness * input.vModelScale;
    let exitPoint = input.vPosition + transmissionRay;

    let txRoughness = roughness * clamp(ior * 2.0 - 2.0, 0.0, 1.0);
    let txLod = log2(colorTexDims.x) * txRoughness;

    var transmittedColor = sampleScreenCopy(uOpaqueColorTexture, uBrdfLutSampler, exitPoint, txLod).rgb;

    transmittedColor = decodeToLinear(transmittedColor);

    let attenuationDistance = material.transmissionVolume.z;
    if (thickness > 0.0 && attenuationDistance < 1e9) {
      let attenuationColor = material.attenuationColorIrid.rgb;
      let attCoeff = -log(max(attenuationColor, vec3(1e-6))) / attenuationDistance;
      transmittedColor *= exp(-attCoeff * length(transmissionRay));
    }

    let txIorRatio = (ior - 1.0) / (ior + 1.0);
    let txF0 = txIorRatio * txIorRatio;
    let txNdotV = max(dot(normal, viewDir), 0.0);
    let txFc5 = exp2((-5.55473 * txNdotV - 6.98316) * txNdotV);
    let txF = f90 * (txF0 + (1.0 - txF0) * txFc5);
    let effectiveTx = txFactor * (1.0 - txF);

    emissive += transmittedColor * albedo * effectiveTx;
    albedo *= (1.0 - txFactor);
  }
`}},gl:{vertex:{end:`
  vModelScale = vec3(
    length(modelMatrix[0].xyz),
    length(modelMatrix[1].xyz),
    length(modelMatrix[2].xyz)
  );
`},fragment:{material:`
  {
    float transmissionFactor = material.transmissionVolume.x;
    float thicknessFactor = material.transmissionVolume.y;
    float ior = material.pbrParams.w;

    float txFactor = transmissionFactor * sampleTransmission(vUV).r;
    float thickness = thicknessFactor * sampleThickness(vUV).g;

    vec2 colorTexDims = vec2(textureSize(uOpaqueColorTexture, 0));

    vec3 refractedDir = refract(-viewDir, normal, 1.0 / ior);
    vec3 transmissionRay = normalize(refractedDir) * thickness * vModelScale;
    vec3 exitPoint = vPosition + transmissionRay;

    float txRoughness = roughness * clamp(ior * 2.0 - 2.0, 0.0, 1.0);
    float txLod = log2(colorTexDims.x) * txRoughness;

    vec3 transmittedColor = sampleScreenCopy(uOpaqueColorTexture, exitPoint, txLod).rgb;

    transmittedColor = decodeToLinear(transmittedColor);

    float attenuationDistance = material.transmissionVolume.z;
    if (thickness > 0.0 && attenuationDistance < 1e9) {
      vec3 attenuationColor = material.attenuationColorIrid.rgb;
      vec3 attCoeff = -log(max(attenuationColor, vec3(1e-6))) / attenuationDistance;
      transmittedColor *= exp(-attCoeff * length(transmissionRay));
    }

    float txIorRatio = (ior - 1.0) / (ior + 1.0);
    float txF0 = txIorRatio * txIorRatio;
    float txNdotV = max(dot(normal, viewDir), 0.0);
    float txFc5 = exp2((-5.55473 * txNdotV - 6.98316) * txNdotV);
    float txF = f90 * (txF0 + (1.0 - txF0) * txFc5);
    float effectiveTx = txFactor * (1.0 - txF);

    emissive += transmittedColor * albedo * effectiveTx;
    albedo *= (1.0 - txFactor);
  }
`}}};var Nc=Ae({factor:{kind:"lane",field:"specularParams",lane:3},color:{kind:"colour",field:"specularParams"},texture:{kind:"texture",slot:"specular"}}),zc=Ae({factor:{kind:"lane",field:"transmissionVolume",lane:3},ior:{kind:"lane",field:"attenuationColorIrid",lane:3},thicknessMinimum:{kind:"scalar",field:"iridescenceThicknessMinimum"},thicknessMaximum:{kind:"scalar",field:"iridescenceThickness"},texture:{kind:"texture",slot:"iridescence"}}),Hc=Ae({factor:{kind:"lane",field:"transmissionVolume",lane:0},thickness:{kind:"lane",field:"transmissionVolume",lane:1},attenuationDistance:{kind:"lane",field:"transmissionVolume",lane:2},attenuationColor:{kind:"colour",field:"attenuationColorIrid"},texture:{kind:"texture",slot:"transmission"},thicknessTexture:{kind:"texture",slot:"thickness"}}),qc=Ae({factor:{kind:"lane",field:"clearcoatParams",lane:0},roughness:{kind:"lane",field:"clearcoatParams",lane:1},normalScale:{kind:"lane",field:"clearcoatParams",lane:2},texture:{kind:"texture",slot:"clearcoat"},roughnessTexture:{kind:"texture",slot:"clearcoatRoughness"},normalTexture:{kind:"texture",slot:"clearcoatNormal",readonly:!0}}),Kc=Ae({color:{kind:"colour",field:"sheenParams"},roughness:{kind:"lane",field:"sheenParams",lane:3},texture:{kind:"texture",slot:"sheen"}}),Wc=Ae({strength:{kind:"lane",field:"anisotropyParams",lane:0},rotation:{kind:"lane",field:"anisotropyParams",lane:1},texture:{kind:"texture",slot:"anisotropy",readonly:!0}}),le=class extends Ie{emissive;specular;iridescence;transmission;clearcoat;sheen;anisotropy;_featureBits=[];constructor(e={}){let{emissive:t,specular:r,iridescence:o,transmission:s,clearcoat:i,sheen:n,anisotropy:a}=e;super({...e,alphaMode:e.alphaMode??"opaque",doubleSided:e.doubleSided??!1}),s&&(this._passBit=this._passBit&~G.MATERIAL_PASS_MASK|G.TRANSMISSION);let c={baseColor:e.baseColorTexture,metallicRoughness:e.metallicRoughnessTexture,occlusion:e.occlusionTexture,normal:e.normalTexture??fs,...e.textures};t&&(c.emissive=t.texture,this._featureBits.push(Fi)),r&&(c.specular=r.colorTexture??r.texture,this._featureBits.push(zi)),o&&(c.iridescence=o.texture??o.thicknessTexture,this._featureBits.push(Gi)),s&&(c.transmission=s.texture,c.thickness=s.thicknessTexture,this._featureBits.push(qi)),i&&(c.clearcoat=i.texture,c.clearcoatRoughness=i.roughnessTexture,i.normalTexture?(c.clearcoatNormal=i.normalTexture,this._featureBits.push(Ui)):this._featureBits.push(Vi)),n&&(c.sheen=n.texture??n.roughnessTexture,this._featureBits.push(Ni)),a&&(a.texture?(c.anisotropy=a.texture,this._featureBits.push(ys)):this._featureBits.push(xs)),this._deriveLayoutFromBits([_r,it,...this._featureBits,...this.extraBits],c);let l=this.data;l.pbrParams[0]=e.metallic??0,l.pbrParams[1]=e.roughness??1,l.pbrParams[2]=e.occlusionStrength??1,l.pbrParams[3]=e.ior??1.5,l.normalScale=e.normalScale??1,l.transmissionVolume[2]=1e10;let u=l.attenuationColorIrid;if(We(u,0,oe.shared.setValue(16777215)),u[3]=1.3,t){let h=this.emissive=new Li(this);h.color=t.color??16777215,h.strength=t.strength??1}if(r){let h=this.specular=new Nc(this);h.color=r.color??16777215,h.factor=r.factor??1}if(o){let h=this.iridescence=new zc(this);h.factor=o.factor??1,h.ior=o.ior??1.3,h.thicknessMaximum=o.thicknessMaximum??400,h.thicknessMinimum=o.thicknessMinimum??0}if(s){let h=this.transmission=new Hc(this);h.factor=s.factor??1,h.thickness=s.thickness??0,h.attenuationDistance=s.attenuationDistance??1e10,h.attenuationColor=s.attenuationColor??16777215}if(i){let h=this.clearcoat=new qc(this);h.factor=i.factor??1,h.roughness=i.roughness??0,h.normalScale=i.normalScale??1}if(n){let h=this.sheen=new Kc(this);h.color=n.color??16777215,h.roughness=n.roughness??0}if(a){let h=this.anisotropy=new Wc(this);h.strength=a.strength??1,h.rotation=a.rotation??0}}_descriptorByEnvKey=Object.create(null);getPrimaryDescriptor(e){this._variantDirty&&(this._descriptorByEnvKey=Object.create(null),this._variantDirty=!1);let t=e._envBit,r=t.name,o=this._descriptorByEnvKey[r];if(o)return o;let s=[_r,t],i=[_r,t];return e.environment!==null&&(s.push($r),i.push($r)),s.push(jr),i.push(jr),s.push(it),i.push(it),s.push(...this._featureBits),i.push(...this._featureBits),s.push(...this.extraBits),i.push(...this.extraBits),this._alphaMode==="mask"&&(s.push($e),i.push($e)),o=new tr({}),o.update({bitsGpu:s,bitsGl:i}),this._descriptorByEnvKey[r]=o,o}_toOptions(){let{emissive:e,specular:t,iridescence:r,transmission:o,clearcoat:s,sheen:i,anisotropy:n,textures:a}=this;return{...super._toOptions(),metallic:this.metallic,roughness:this.roughness,occlusionStrength:this.occlusionStrength,ior:this.ior,normalScale:this.normalScale,normalTexture:a.normal,metallicRoughnessTexture:a.metallicRoughness,occlusionTexture:a.occlusion,emissive:e&&je(e),specular:t&&je(t),iridescence:r&&je(r),transmission:o&&je(o),clearcoat:s&&je(s),sheen:i&&je(i),anisotropy:n&&je(n)}}get metallic(){return this.data.pbrParams[0]}set metallic(e){this.data.pbrParams[0]!==Math.fround(e)&&(this.data.pbrParams[0]=e,this.update())}get roughness(){return this.data.pbrParams[1]}set roughness(e){this.data.pbrParams[1]!==Math.fround(e)&&(this.data.pbrParams[1]=e,this.update())}get occlusionStrength(){return this.data.pbrParams[2]}set occlusionStrength(e){this.data.pbrParams[2]!==Math.fround(e)&&(this.data.pbrParams[2]=e,this.update())}get ior(){return this.data.pbrParams[3]}set ior(e){this.data.pbrParams[3]!==Math.fround(e)&&(this.data.pbrParams[3]=e,this.update())}get normalScale(){return this.data.normalScale}set normalScale(e){this.data.normalScale=e}destroy(e){if(this.destroyed)return;super.destroy(e),this._descriptorByEnvKey=null,this._featureBits=null;let t=this;t.emissive=void 0,t.specular=void 0,t.iridescence=void 0,t.transmission=void 0,t.clearcoat=void 0,t.sheen=void 0,t.anisotropy=void 0}};function $c(e){let t=e.pbrMetallicRoughness,r=e.extensions,o=[t?.baseColorTexture,t?.metallicRoughnessTexture,e.normalTexture,e.occlusionTexture,e.emissiveTexture,r?.KHR_materials_transmission?.transmissionTexture,r?.KHR_materials_volume?.thicknessTexture,r?.KHR_materials_clearcoat?.clearcoatTexture,r?.KHR_materials_clearcoat?.clearcoatRoughnessTexture,r?.KHR_materials_clearcoat?.clearcoatNormalTexture,r?.KHR_materials_sheen?.sheenColorTexture,r?.KHR_materials_sheen?.sheenRoughnessTexture,r?.KHR_materials_specular?.specularTexture,r?.KHR_materials_specular?.specularColorTexture,r?.KHR_materials_iridescence?.iridescenceTexture,r?.KHR_materials_iridescence?.iridescenceThicknessTexture,r?.KHR_materials_anisotropy?.anisotropyTexture];for(let s of o){let i=s?.extensions?.KHR_texture_transform;if(i)return i}}var xr=new Set;function ie(e,t,r){if(!t)return;let o=t.texCoord??0;if(o!==0){let i=`binding:${e}:${o}`;xr.has(i)||(xr.add(i),j(`[@pixi/3d] ${e} on material "${r}" uses texCoord=${o}; multi-UV-set support is not yet implemented and the texture will sample from UV0 (may apply to other materials in this asset).`))}let s=t.extensions?.KHR_texture_transform?.texCoord;if(s!==void 0&&s!==o){let i=`transform:${e}:${s}`;xr.has(i)||(xr.add(i),j(`[@pixi/3d] KHR_texture_transform on ${e} (material "${r}") overrides texCoord (binding=${o}, transform=${s}); per-binding texCoord overrides are not supported and the binding's texCoord will be used instead.`))}}function jc(e){let t=e.name??"<unnamed>",r=e.pbrMetallicRoughness;ie("baseColorTexture",r?.baseColorTexture,t),ie("metallicRoughnessTexture",r?.metallicRoughnessTexture,t),ie("normalTexture",e.normalTexture,t),ie("occlusionTexture",e.occlusionTexture,t),ie("emissiveTexture",e.emissiveTexture,t),ie("transmissionTexture",e.extensions?.KHR_materials_transmission?.transmissionTexture,t),ie("thicknessTexture",e.extensions?.KHR_materials_volume?.thicknessTexture,t),ie("clearcoatTexture",e.extensions?.KHR_materials_clearcoat?.clearcoatTexture,t),ie("clearcoatRoughnessTexture",e.extensions?.KHR_materials_clearcoat?.clearcoatRoughnessTexture,t),ie("clearcoatNormalTexture",e.extensions?.KHR_materials_clearcoat?.clearcoatNormalTexture,t),ie("sheenColorTexture",e.extensions?.KHR_materials_sheen?.sheenColorTexture,t),ie("sheenRoughnessTexture",e.extensions?.KHR_materials_sheen?.sheenRoughnessTexture,t),ie("specularTexture",e.extensions?.KHR_materials_specular?.specularTexture,t),ie("specularColorTexture",e.extensions?.KHR_materials_specular?.specularColorTexture,t),ie("anisotropyTexture",e.extensions?.KHR_materials_anisotropy?.anisotropyTexture,t)}function Yc(e){let t=e.name??"<unnamed>";ie("baseColorTexture",e.pbrMetallicRoughness?.baseColorTexture,t)}function Ki(e){let[t,r]=e.offset??[0,0],[o,s]=e.scale??[1,1],i=e.rotation??0,n=Math.cos(i),a=Math.sin(i);return new jt(o*n,o*a,-s*a,s*n,t,r)}function Wi(e){return e.alphaMode==="BLEND"?"blend":e.alphaMode==="MASK"?"mask":"opaque"}function Ye(e){return[Ke(e[0]),Ke(e[1]),Ke(e[2])]}function Xc(e,t){Yc(e);let r={alphaMode:Wi(e),alphaCutoff:e.alphaCutoff,doubleSided:e.doubleSided??!1,vertexColors:!0},o=e.pbrMetallicRoughness;o?.baseColorFactor!==void 0&&(r.baseColor=Ye(o.baseColorFactor),r.alpha=o.baseColorFactor[3]),o?.baseColorTexture!==void 0&&(r.baseColorTexture=t.textures[o.baseColorTexture.index]);let s=o?.baseColorTexture?.extensions?.KHR_texture_transform;return s&&(r.uvTransform=Ki(s)),new Rt(r)}function Qc(e,t){jc(e);let r={alphaMode:Wi(e),alphaCutoff:e.alphaCutoff,doubleSided:e.doubleSided??!1,metallic:1,roughness:1,vertexColors:!0};if(e.normalTexture!==void 0&&(r.normalTexture=t.textures[e.normalTexture.index],e.normalTexture.scale!==void 0&&(r.normalScale=e.normalTexture.scale)),e.emissiveFactor||e.emissiveTexture){let h={color:Ye(e.emissiveFactor??[0,0,0]),strength:e.extensions?.KHR_materials_emissive_strength?.emissiveStrength??1};e.emissiveTexture&&(h.texture=t.textures[e.emissiveTexture.index]),r.emissive=h}if(e.occlusionTexture&&(r.occlusionTexture=t.textures[e.occlusionTexture.index],e.occlusionTexture.strength!==void 0&&(r.occlusionStrength=e.occlusionTexture.strength)),e.pbrMetallicRoughness){let h=e.pbrMetallicRoughness;h.baseColorFactor!==void 0&&(r.baseColor=Ye(h.baseColorFactor),r.alpha=h.baseColorFactor[3]),h.metallicFactor!==void 0&&(r.metallic=h.metallicFactor),h.roughnessFactor!==void 0&&(r.roughness=h.roughnessFactor),h.baseColorTexture!==void 0&&(r.baseColorTexture=t.textures[h.baseColorTexture.index]),h.metallicRoughnessTexture!==void 0&&(r.metallicRoughnessTexture=t.textures[h.metallicRoughnessTexture.index])}let o=$c(e);o&&(r.uvTransform=Ki(o));let s=e.extensions?.KHR_materials_transmission;if(s){let h={factor:s.transmissionFactor??0};s.transmissionTexture&&(h.texture=t.textures[s.transmissionTexture.index]);let d=e.extensions?.KHR_materials_volume;d&&(h.thickness=d.thicknessFactor??0,h.attenuationDistance=d.attenuationDistance??1/0,h.attenuationColor=Ye(d.attenuationColor??[1,1,1]),d.thicknessTexture&&(h.thicknessTexture=t.textures[d.thicknessTexture.index])),r.transmission=h,((h.factor??0)>0||h.texture!==void 0)&&r.alphaMode!=="opaque"&&(j(`[@pixi/3d] Material "${e.name??"<unnamed>"}" combines KHR_materials_transmission with alphaMode="${e.alphaMode??"OPAQUE"}"; the glTF spec leaves this undefined. Coercing alphaMode to OPAQUE so the transmission pass handles transparency.`),r.alphaMode="opaque")}let i=e.extensions?.KHR_materials_ior;i&&(r.ior=i.ior??1.5);let n=e.extensions?.KHR_materials_iridescence;if(n){let h={factor:n.iridescenceFactor??0,ior:n.iridescenceIor??1.3,thicknessMinimum:n.iridescenceThicknessMinimum??100,thicknessMaximum:n.iridescenceThicknessMaximum??400},d=n.iridescenceTexture?.index,m=n.iridescenceThicknessTexture?.index;d!==void 0&&(h.texture=t.textures[d]),m!==void 0&&(h.thicknessTexture=t.textures[m]),r.iridescence=h,d!==void 0&&m!==void 0&&d!==m&&j(`[@pixi/3d] KHR_materials_iridescence on material "${e.name??"<unnamed>"}" references two different textures for iridescenceTexture (R=factor) and iridescenceThicknessTexture (G=thickness); PixiJS 3D packs both into one slot (R+G). The factor texture will be used and iridescence thickness will be sampled from its G channel. Repack into a single image with factor in R and thickness in G for the intended look.`)}let a=e.extensions?.KHR_materials_clearcoat;if(a){let h={factor:a.clearcoatFactor??0,roughness:a.clearcoatRoughnessFactor??0};a.clearcoatTexture&&(h.texture=t.textures[a.clearcoatTexture.index]),a.clearcoatRoughnessTexture&&(h.roughnessTexture=t.textures[a.clearcoatRoughnessTexture.index]),a.clearcoatNormalTexture&&(h.normalTexture=t.textures[a.clearcoatNormalTexture.index],a.clearcoatNormalTexture.scale!==void 0&&(h.normalScale=a.clearcoatNormalTexture.scale)),r.clearcoat=h}let c=e.extensions?.KHR_materials_sheen;if(c){let h={color:Ye(c.sheenColorFactor??[0,0,0]),roughness:c.sheenRoughnessFactor??0},d=c.sheenColorTexture?.index,m=c.sheenRoughnessTexture?.index;d!==void 0&&(h.texture=t.textures[d]),m!==void 0&&(h.roughnessTexture=t.textures[m]),r.sheen=h,d!==void 0&&m!==void 0&&d!==m&&j(`[@pixi/3d] KHR_materials_sheen on material "${e.name??"<unnamed>"}" references two different textures for sheenColor and sheenRoughness; PixiJS 3D packs both into one slot (RGB+A). The colour texture will be used and sheen roughness will be sampled from its alpha channel (usually 1.0 on an sRGB colour texture, effectively giving factor-only roughness). Repack into a single RGBA image with roughness in alpha for the intended look.`)}let l=e.extensions?.KHR_materials_specular;if(l){let h={factor:l.specularFactor??1,color:Ye(l.specularColorFactor??[1,1,1])},d=l.specularColorTexture?.index,m=l.specularTexture?.index;d!==void 0&&(h.colorTexture=t.textures[d]),m!==void 0&&(h.texture=t.textures[m]),r.specular=h,d!==void 0&&m!==void 0&&d!==m&&j(`[@pixi/3d] KHR_materials_specular on material "${e.name??"<unnamed>"}" references two different textures for specularColor (RGB) and specular (A); PixiJS 3D packs both into one slot (RGB+A). The colour texture will be used and specular factor will be sampled from its alpha channel (usually 1.0 on an sRGB colour texture, effectively giving factor-only strength). Repack into a single RGBA image with factor in alpha for the intended look.`)}let u=e.extensions?.KHR_materials_anisotropy;if(u){let h={strength:u.anisotropyStrength??0,rotation:u.anisotropyRotation??0},d=u.anisotropyTexture?.index;d!==void 0&&(h.texture=t.textures[d]),r.anisotropy=h}return new le(r)}function Zc(e,t){return e.extensions?.KHR_materials_unlit?Xc(e,t):Qc(e,t)}function $i(e,t){let r=e.materials??[];r.forEach((o,s)=>{let i=Zc(o,t);i.label=o.name,t.materials[s]=i,o.name&&(t.material[o.name]=i)}),e.meshes?.some(o=>o.primitives.some(s=>s.material===void 0))&&(t.materials[r.length]=new le({metallic:1,roughness:1}))}var Jc={directional:0,point:1,spot:2};function ji(e,t){e.extensions?.KHR_lights_punctual?.lights&&(t.lights=e.extensions.KHR_lights_punctual.lights.map(r=>{let o=r.spot?.outerConeAngle??Math.PI/4,s=r.spot?.innerConeAngle??0;return{name:r.name,color:Ye(r.color??[1,1,1]),intensity:r.intensity,type:Jc[r.type],range:r.range??0,coneAngle:o*Kt,penumbra:o>0?Math.max(0,Math.min(1,1-s/o)):0}}))}var yr=5126,el={0:"point-list",1:"line-list",2:"line-strip",3:"line-strip",4:"triangle-list",5:"triangle-strip",6:"triangle-list"};async function tl(e,t,r){let o={},s=r.extensions?.KHR_draco_mesh_compression;if(s)Object.assign(o,await Di(e,t,r,s));else{if(r.indices!==void 0){let a=Re(e,t,r.indices);o.indices=a instanceof Uint8Array?new Uint16Array(a):a}for(let a in r.attributes){let c=hr[a];if(c){let l=r.attributes[a],u=Re(e,t,l),h=e.accessors?.[l];if((c==="colors"||c==="colors1")&&h){o[c]=ur(u,h.type==="VEC3"?3:4);continue}o[c]=u}else Pe(`pixijs-3d-custom-attribute-${a}`,`[@pixi/3d] custom attribute ${a} skipped`)}if(r.targets){let a=rl(e,t,r.targets);a&&(o.morphTargets=a)}}let i=r.attributes.TEXCOORD_0;i!==void 0&&e.accessors&&(o.uvs=Yi(o.uvs,e.accessors[i]));let n=r.attributes.POSITION;if(n!==void 0&&e.accessors){let a=e.accessors[n];o.positions=Yi(o.positions,a);let{min:c,max:l}=a;if(c&&l){let u=a.normalized?pr[a.componentType]:1;o.bounds3D=new te(new H(c[0]*u,c[1]*u,c[2]*u),new H(l[0]*u,l[1]*u,l[2]*u))}else if(a.componentType!==yr)throw new Error(`[@pixi/3d] POSITION accessor ${n} stores integers but has no min and max, which glTF requires and the bounds come from.`)}return o.topology=el[r.mode??4],new k(o)}function Yi(e,t){return t.componentType===yr||!ArrayBuffer.isView(e)?e:{buffer:new Dt({data:t.type==="VEC3"?ls(e):e,usage:ve.VERTEX|ve.COPY_DST}),format:Ii(t)}}function rl(e,t,r){let o=[],s=0;for(let i=0;i<r.length;i++){let n=r[i].POSITION;if(n===void 0){j(`[@pixi/3d] morph target ${i} has no POSITION deltas; rendering base pose.`);return}let a=e.accessors?.[n];if(a&&a.componentType!==yr){j(`[@pixi/3d] morph target ${i} uses non-float POSITION deltas, which are not supported; rendering base pose.`);return}let c={positions:Re(e,t,n,!0)},l=r[i].NORMAL;if(l!==void 0){let u=e.accessors?.[l];u&&u.componentType!==yr?j(`[@pixi/3d] morph target ${i} has non-float NORMAL deltas; morphing positions only.`):(c.normals=Re(e,t,l,!0),s++)}o.push(c)}if(s>0&&s<o.length){j("[@pixi/3d] morph targets mix NORMAL deltas; morphing positions only.");for(let i of o)i.normals=void 0}return o.length>0?o:void 0}async function Xi(e,t,r){e.meshes&&await Promise.all(e.meshes.map(async(o,s)=>{let i=await Promise.all(o.primitives.map(a=>tl(e,t,a))),n=i[0]?.morphTargetCount??0;for(let a=1;a<i.length;a++)i[a].morphTargetCount!==n&&j(`[@pixi/3d] mesh ${s} primitive ${a} has ${i[a].morphTargetCount} morph targets, expected ${n} (all primitives of a mesh must match).`);r.geometries[s]=i,o.name&&i.length>0&&(r.geometry[o.name]=i[0])}))}function Qi(e,t){e.nodes&&(t.nodes=e.nodes.map((r,o)=>{let s=r.children??[],i={label:r.name||`node_${o}`,children:s};if(r.matrix&&r.matrix.length===16?(i.position=new Float32Array(3),i.rotation=new Float32Array(4),i.scale=new Float32Array(3),ol(r.matrix,i.position,i.rotation,i.scale)):(r.translation&&(i.position=new Float32Array(r.translation)),r.scale&&(i.scale=new Float32Array(r.scale)),r.rotation&&(i.rotation=new Float32Array(r.rotation))),r.camera!==void 0&&(i.camera=r.camera),r.mesh!==void 0){i.geometry=r.mesh;let n=e.meshes?.[r.mesh];if(n){let a=e.materials?.length??0;i.materials=n.primitives.map(l=>l.material??a);let c=r.weights??n.weights;c&&(i.weights=c)}}return r.extensions&&(r.extensions.KHR_lights_punctual&&(i.light=r.extensions.KHR_lights_punctual.light),r.extensions.KHR_node_visibility?.visible===!1&&(i.visible=!1)),r.skin!==void 0&&(i.skin=r.skin),i}))}function ol(e,t,r,o){let s=e,i=Math.sqrt(s[0]*s[0]+s[1]*s[1]+s[2]*s[2]),n=Math.sqrt(s[4]*s[4]+s[5]*s[5]+s[6]*s[6]),a=Math.sqrt(s[8]*s[8]+s[9]*s[9]+s[10]*s[10]);s[0]*(s[5]*s[10]-s[9]*s[6])-s[4]*(s[1]*s[10]-s[9]*s[2])+s[8]*(s[1]*s[6]-s[5]*s[2])<0&&(i=-i),t[0]=s[12],t[1]=s[13],t[2]=s[14];let c=1/i,l=1/n,u=1/a,h=s[0]*c,d=s[1]*c,m=s[2]*c,f=s[4]*l,p=s[5]*l,g=s[6]*l,_=s[8]*u,w=s[9]*u,v=s[10]*u,x=h+p+v;if(x>0){let b=.5/Math.sqrt(x+1);r[3]=.25/b,r[0]=(g-w)*b,r[1]=(_-m)*b,r[2]=(d-f)*b}else if(h>p&&h>v){let b=2*Math.sqrt(1+h-p-v);r[3]=(g-w)/b,r[0]=.25*b,r[1]=(f+d)/b,r[2]=(_+m)/b}else if(p>v){let b=2*Math.sqrt(1+p-h-v);r[3]=(_-m)/b,r[0]=(f+d)/b,r[1]=.25*b,r[2]=(w+g)/b}else{let b=2*Math.sqrt(1+v-h-p);r[3]=(d-f)/b,r[0]=(_+m)/b,r[1]=(w+g)/b,r[2]=.25*b}o[0]=i,o[1]=n,o[2]=a}function Zi(e,t){e.scenes&&(t.scenes=e.scenes.map(r=>({children:r.nodes,name:r.name})),e.scene!==void 0&&e.scene<t.scenes.length&&(t.defaultScene=e.scene))}var Xe=new Y,sl=new Y,il=new Y,At=new H,Ft=new He,Yr=new H,nl=new H(1,1,1),al=1e-6;function en(e,t,r){if(!e.skins){r.skins=[];return}let o=ll(e.nodes),s=new Map,i=[],n=[],a=e.skins.map(u=>({skinRaw:u,parentNode:hl(u.joints,o),nodes:[]})),c=u=>{if(u.nodes=dl(u.skinRaw.joints,u.parentNode,o),!!r.nodes)for(let h of u.nodes){if(tn(e.nodes,h,s))continue;let d=r.nodes[h];d&&(d.isJoint=!0)}};a.forEach(c);let l=!0;for(;l;){l=!1;for(let u of a){let h=ul(u.parentNode,o,e.nodes,r.nodes);h!==u.parentNode&&(u.parentNode=h,c(u),l=!0)}}for(let{skinRaw:u,parentNode:h,nodes:d}of a){let m=Re(e,t,u.inverseBindMatrices),f=u.joints,p=new Map;d.forEach((T,P)=>p.set(T,P));let g=d.length,_=new Int16Array(g),w=new Int32Array(g);for(let T=0;T<g;T++){let P=d[T],I=o[P];w[T]=P;let y=p.get(I);_[T]=y!==void 0?y:-1}let v=new Int16Array(f.length);for(let T=0;T<f.length;T++)v[T]=p.get(f[T]);let x=d.map(T=>e.nodes?.[T]?.name||`node_${T}`),b=i.findIndex(T=>Ji(T.skeletonNodes,w)&&Ji(T.inverseBindMatrices,m));if(b!==-1){n.push(b);continue}n.push(i.length),i.push({name:u.name,inverseBindMatrices:m,skeletonParent:_,skeletonNodes:w,skeletonJoints:v,skeletonLabels:x,parentNode:h,bindShapeMatrix:cl(f[0],h,o,r.nodes,m)})}if(r.skins=i,r.nodes)for(let u of r.nodes)u.skin!==void 0&&(u.skin=n[u.skin])}function cl(e,t,r,o,s){if(e===void 0||!o)return;Xe.identity();for(let c=e;c!==-1&&c!==t;c=r[c]){let l=o[c];l&&(l.position?At.fromArray(l.position):At.set(0,0,0),l.rotation?Ft.fromArray(l.rotation):Ft.set(0,0,0,1),Xe.premultiply(sl.compose(At,Ft,l.scale?Yr.fromArray(l.scale):nl)))}Xe.multiply(il.fromArray(s));let i=Xe.elements,n=!0;for(let c=0;c<16&&n;c++)n=Math.abs(i[c]-(c%5===0?1:0))<al;if(n)return;let a=Xe.determinant();if(!(a===0||!Number.isFinite(a)))return Xe.decompose(At,Ft,Yr),Xe.compose(At,Ft,Yr),new Float32Array(Xe.elements)}function Ji(e,t){if(e===t)return!0;if(e.length!==t.length)return!1;for(let r=0;r<e.length;r++)if(e[r]!==t[r])return!1;return!0}function ll(e){let t=new Int32Array(e?.length||0).fill(-1);return e?.forEach((r,o)=>{r.children?.forEach(s=>{t[s]=o})}),t}function tn(e,t,r){let o=r.get(t);if(o!==void 0)return o;r.set(t,!1);let s=e?.[t],i=s?.mesh!==void 0;if(!i&&s?.children){for(let n of s.children)if(tn(e,n,r)){i=!0;break}}return r.set(t,i),i}function hl(e,t){let r=new Set(e),o;for(let s of e){let i=t[s];if(r.has(i))continue;let n=[];for(let a=i;a!==-1;a=t[a])n.push(a);if(o=o?o.filter(a=>n.includes(a)):n,!o.length)return-1}return o?.[0]??-1}function ul(e,t,r,o){let s=e;for(let i=e;i!==-1;i=t[i]){let n=r?.[i];(n?.mesh!==void 0&&n.skin!==void 0||o?.[i]?.isJoint)&&(s=t[i])}return s}function dl(e,t,r){let o=new Set;for(let n of e){let a=n;for(;a!==-1&&a!==t&&!o.has(a);)o.add(a),a=r[a]}let s=new Map,i=n=>{if(s.has(n))return s.get(n);let a=0,c=n;for(;c!==-1;)a++,c=r[c];return s.set(n,a),a};return Array.from(o).sort((n,a)=>i(n)-i(a))}var ml={wrapS:10497,wrapT:10497,magFilter:9729,minFilter:9987};function on(e,t,r){e.textures&&e.textures.forEach((o,s)=>{let i=t[o.source],n={...ml,...e.samplers?.[o.sampler]},a=i.source.style;a.addressModeU=rn(n.wrapS),a.addressModeV=rn(n.wrapT),a.magFilter=fl(n.magFilter),a.minFilter=pl(n.minFilter),i.source.autoGenerateMipmaps=!(i.source instanceof er)&&gl(n.minFilter),r.textures[s]=i,o.name&&(r.texture[o.name]=i)})}function rn(e){switch(e){case 33071:return"clamp-to-edge";case 33648:return"mirror-repeat";case 10497:return"repeat";default:return"repeat"}}function fl(e){return e===9728?"nearest":"linear"}function pl(e){return e===9728||e===9984||e===9986?"nearest":"linear"}function gl(e){return e!==9728&&e!==9729}async function br(e,t=[],r=[]){let o={};Qi(e,o),Zi(e,o),ji(e,o),Ai(e,o);let s=new fr(o);return Ri(e,t,s),en(e,t,o),on(e,r,s),await Xi(e,t,s),$i(e,s),s}function sn(e){let t=new DataView(e),r=t.getUint32(0,!0),o=t.getUint32(4,!0),s=t.getUint32(8,!0);if(r!==1179937895)throw new Error(`Invalid GLB magic: ${r.toString(16)}`);if(o<2)throw new Error(`Unsupported GLB version: ${o}`);let i,n=[],a=12;for(;a<s;){let c=t.getUint32(a,!0),l=t.getUint32(a+4,!0);if(a+=8,l===1313821514){let u=new TextDecoder().decode(new Uint8Array(e,a,c));i=JSON.parse(u)}else if(l===5130562){let u=e.slice(a,a+c);n.push(u)}a+=c}if(!i)throw new Error("GLB file contains no JSON chunk");return{json:i,buffers:n}}var nn;Yt.register({clear:()=>{nn=void 0}});async function vr(e,t,r,o){let s=e.images??[],i=[],n=[],a=Array.from(await xl(e,o),async([l,u])=>{let h=s[l];if(h.uri){let d=h.uri.startsWith("data:")?h.uri:t+h.uri;i.push(d),n[l]=await o.load({src:d,parser:u})}else if(h.bufferView!==void 0){let d=await yl(h.bufferView,h.mimeType,e,await r);i.push(d);try{n[l]=await o.load({src:d,parser:u})}finally{URL.revokeObjectURL(d)}}}),c=(await Promise.allSettled([...a,r])).find(l=>l.status==="rejected");if(c)throw await o.unload(i),c.reason;return{textures:n,urls:i}}var _l=[{name:"KHR_texture_basisu",parser:"ktx2"},{name:"EXT_texture_avif",parser:"texture"},{name:"EXT_texture_webp",parser:"texture"}];async function xl(e,t){let r=new Map,o=e.textures??[],s={KHR_texture_basisu:t.parsers.some(i=>i.id==="ktx2"),EXT_texture_avif:o.some(i=>i.extensions?.EXT_texture_avif)&&await(nn??=Jo.test()),EXT_texture_webp:!0};return o.forEach((i,n)=>{let a=i.extensions??{},c=_l.find(({name:l})=>s[l]&&a[l]);if(c)i.source=a[c.name].source,r.set(i.source,c.parser);else if(i.source!==void 0)r.set(i.source,"texture");else throw a.KHR_texture_basisu?new Error(`[@pixi/3d] glTF texture ${n} has only a KHR_texture_basisu (KTX2) image, which needs pixi's KTX2 loader: import 'pixi.js/ktx2' before loading the model`):a.EXT_texture_avif?new Error(`[@pixi/3d] glTF texture ${n} has only an EXT_texture_avif image, and this browser can't decode AVIF`):new Error(`[@pixi/3d] glTF texture ${n} has no PNG, JPEG, WebP, AVIF or KTX2 image`)}),r}async function yl(e,t,r,o){let s=r.bufferViews[e],i=o[s.buffer],n=new Blob([new Uint8Array(i,s.byteOffset||0,s.byteLength)],{type:t||"image/png"});return URL.createObjectURL(n)}var an={extension:{type:fe.LoadParser,name:"loadGlb"},name:"loadGlb",id:"glb",test(e){return Jt(e,"model/gltf-binary")||ze(e,".glb")},async load(e,t,r){let o=await(await fetch(e)).arrayBuffer(),s=e.substring(0,e.lastIndexOf("/")+1),{json:i,buffers:n}=sn(o);bl(i.buffers??[],n),await mr(i,n);let a=await vr(i,s,n,r),c=await br(i,n,a.textures);return c._imageUrls.push(...a.urls),c},async unload(e,t,r){for(let o of e.materials)o.destroy();await r.unload(e._imageUrls),e.destroy()}};function bl(e,t){for(let r=t.length;r<e.length;r++)e[r].extensions?.EXT_meshopt_compression?.fallback===!0||e[r].extensions?.KHR_meshopt_compression?.fallback===!0||j(`[@pixi/3d] GLB buffer ${r} ("${e[r].uri??"no uri"}") lives outside the container; external GLB buffers are not loaded, so anything reading it will come back empty.`),t.push(new ArrayBuffer(0))}var cn={extension:{type:fe.LoadParser,name:"loadGltf"},name:"loadGltf",id:"gltf",test(e){return Jt(e,"model/gltf+json")||ze(e,".gltf")},async load(e,t,r){let o=await(await fetch(e)).json(),s=e.substring(0,e.lastIndexOf("/")+1),i=(o.buffers||[]).map(async l=>{if(l.uri){if(l.uri.startsWith("data:"))return await(await fetch(l.uri)).arrayBuffer();let u=s+l.uri;return await(await fetch(u)).arrayBuffer()}if(l.extensions?.EXT_meshopt_compression?.fallback===!0||l.extensions?.KHR_meshopt_compression?.fallback===!0)return new ArrayBuffer(0);throw new Error("GLTF buffer has no URI")}),n=Promise.all(i).then(async l=>(await mr(o,l),l)),a=await vr(o,s,n,r),c=await br(o,await n,a.textures);return c._imageUrls.push(...a.urls),c},async unload(e,t,r){for(let o of e.materials)o.destroy();await r.unload(e._imageUrls),e.destroy()}};var hn=new Float32Array(1),vl=new Uint32Array(hn.buffer);function Xr(e,t){if(!(e>0))return 0;hn[0]=Math.min(e,Cs);let r=vl[0],o=(r>>>23&255)-112;if(o<=0)return 0;let s=23-t;return(o<<t|r>>>s&(1<<t)-1)+(r>>>s-1&1)}function wl(e,t,r,o){switch(e){case 0:o[0]=1,o[1]=-r,o[2]=-t;break;case 1:o[0]=-1,o[1]=-r,o[2]=t;break;case 2:o[0]=t,o[1]=1,o[2]=r;break;case 3:o[0]=t,o[1]=-1,o[2]=-r;break;case 4:o[0]=t,o[1]=-r,o[2]=1;break;default:o[0]=-t,o[1]=-r,o[2]=-1}}function Tl(e,t){let r=t>>1;for(let o=0;o<r;o++)for(let s=0;s<r;s++){let i=(o*2*t+s*2)*3,n=i+t*3,a=(o*r+s)*3;for(let c=0;c<3;c++)e[a+c]=.25*(e[i+c]+e[i+3+c]+e[n+c]+e[n+3+c])}}function ln(e,t){let r=new Uint32Array(t);for(let o=0;o<t;o++)r[o]=(Xr(e[o*3],6)|Xr(e[o*3+1],6)<<11|Xr(e[o*3+2],5)<<22)>>>0;return r}function un(e,t,r){let{width:o,height:s,data:i}=e,n=new Float64Array(3),a=new Float32Array(t*t*3),c=[];for(let p=0;p<6;p++){for(let _=0;_<t;_++){let w=(_+.5)/t*2-1;for(let v=0;v<t;v++){let x=(v+.5)/t*2-1;wl(p,x,w,n);let b=Math.sqrt(n[0]*n[0]+n[1]*n[1]+n[2]*n[2]),T=(Math.atan2(n[2],n[0])/(2*Math.PI)+.5)*o-.5,P=(.5-Math.asin(n[1]/b)/Math.PI)*s-.5,I=Math.floor(T),y=Math.max(0,Math.floor(P)),C=T-I,S=Math.min(1,Math.max(0,P-y)),D=(I%o+o)%o,M=(D+1)%o,B=Math.min(y,s-1)*o,A=Math.min(y+1,s-1)*o,O=(_*t+v)*3;for(let L=0;L<3;L++){let U=i[(B+D)*3+L]*(1-C)+i[(B+M)*3+L]*C,X=i[(A+D)*3+L]*(1-C)+i[(A+M)*3+L]*C;a[O+L]=U*(1-S)+X*S}}}let g=[ln(a,t*t)];for(let _=t;_>1;_>>=1)Tl(a,_),g.push(ln(a,(_>>1)**2));c.push(new er({resource:g,format:"rg11b10ufloat",width:t,height:t,label:r}))}let[l,u,h,d,m,f]=c;return _e.from({faces:{right:l,left:u,top:h,bottom:d,front:m,back:f},label:r,mipLevelCount:l.mipLevelCount})}var Cl=new TextDecoder("latin1");function dn(e){let t=new Uint8Array(e),r=0,o=()=>{let h=r;for(;r<t.length&&t[r]!==10;)r++;let d=Cl.decode(t.subarray(h,r));return r++,d};for(let h=o();h!=="";h=o())if(h.startsWith("FORMAT=")&&h!=="FORMAT=32-bit_rle_rgbe")throw new Error(`parseRadianceHdr: unsupported pixel format "${h.slice(7)}"; only 32-bit_rle_rgbe is read.`);let s=/^-Y (\d+) \+X (\d+)$/.exec(o().trim());if(!s)throw new Error('parseRadianceHdr: only the standard "-Y <height> +X <width>" orientation is read.');let i=Number(s[1]),n=Number(s[2]),a=new Float32Array(n*i*3),c=new Uint8Array(n*4),l=n>=8&&n<32768,u=new Float64Array(256);for(let h=1;h<256;h++)u[h]=2**(h-136);for(let h=0;h<i;h++){if(l&&t[r]===2&&t[r+1]===2&&(t[r+2]<<8|t[r+3])===n){r+=4;for(let m=0;m<4;m++){let f=0;for(;f<n;){if(r>=t.length)throw new Error("parseRadianceHdr: the file ends inside a scanline.");let p=t[r++];if(p>128){p-=128;let g=t[r++];for(let _=0;_<p;_++)c[f++*4+m]=g}else for(let g=0;g<p;g++)c[f++*4+m]=t[r++]}}}else{if(r+n*4>t.length)throw new Error("parseRadianceHdr: the file ends inside a scanline.");c.set(t.subarray(r,r+n*4)),r+=n*4}let d=h*n*3;for(let m=0;m<n;m++){let f=u[c[m*4+3]];a[d]=(c[m*4]+.5)*f,a[d+1]=(c[m*4+1]+.5)*f,a[d+2]=(c[m*4+2]+.5)*f,d+=3}}return{width:n,height:i,data:a}}function Sl(e){return Math.min(512,Math.max(16,2**Math.floor(Math.log2(e/4))))}var mn={extension:{type:fe.LoadParser,name:"loadHdr"},name:"loadHdr",id:"hdr",test(e){return ze(e,".hdr")},async load(e,t){let r=await fetch(e);if(!r.ok)throw new Error(`loadHdr: fetching ${e} failed with status ${r.status}.`);let o=dn(await r.arrayBuffer()),s=t?.data?.faceSize??Sl(o.width);return un(o,s,Zt.basename(e,".hdr"))},unload(e){let t=Object.values(e.source.faces);e.destroy(!0);for(let r of t)r.destroy()}};var fn=class{stride=0;offset=0;fields;_store;_baseIndex=0;_size=0;constructor(e,t,r){let{layout:o}=e;this._store=e,this._baseIndex=t,this._size=r,this.stride=o.stride,this.offset=t*o.stride,this.fields=o.offsets}get data(){return this._store.data}get u32Data(){return this._store.u32Data}update(e=0,t=this._size-e){let r=this._size;if(!(e>=0&&t>=0&&e+t<=r))throw new RangeError(`update: slots ${e} to ${e+t-1} are outside the batch (${r} slots).`);if(t===0)return;let o=this._baseIndex+e;this._store.markDirtyRange(o,o+t-1)}destroy(){this._store=null}};var pn=class{stride=24;offset=0;_batch;_baseIndex=0;constructor(e,t){this._batch=e,this._baseIndex=t,this.offset=t*24}get data(){return this._batch.storeBuffer.data}update(e=0,t=this._batch.items.length-e){let r=this._batch,o=r.items;if(!(e>=0&&t>=0&&e+t<=o.length))throw new RangeError(`update: slots ${e} to ${e+t-1} are outside the batch (${o.length} slots).`);if(t===0)return;let s=this._baseIndex+e;if(r.storeBuffer.markDirtyRange(s,s+t-1),r.storeBuffer.writesSpheres)for(let i=e,n=e+t;i<n;i++)r._writeSlotSphere(i)}destroy(){this._batch=null}};var gn=class{geometry=null;shader=null;globalBindGroup=null;batchBindGroup=void 0;state=null;topology=null;batchKey=0;textureSetId=0;merged=!1;dead=!1;leftOut=!1;captures=[]};var _n=class{resource;generation=0;tailOwners=0;geometries;constructor(e,t,r){this.resource=e,this.generation=t,this.geometries=r?[r]:null}};var wr=0;function xn(e){let t=e._resourceId,r=e.style?e.style._resourceId:-1,o=e._capturedResourceId!==void 0&&(e._capturedResourceId!==t||e._capturedStyleId!==r);return e._capturedResourceId=t,e._capturedStyleId=r,o}var Dl={geometry:null,shader:null,state:null,topology:"triangle-list",size:0,instanceCount:0,start:0,baseVertex:0,firstInstance:0},yn=0,bn=class{commands=[];count=0;bodyCount=0;dirtyId=0;onCaptureLost;_captures=new Map;_destroyed=!1;captureTick=++yn;_onCaptureResourceLost=e=>{let t=this._captures.get(e)?.geometries;if(t)for(let r of t)ht.prototype.unload.call(r);else xn(e),wr++;this.onCaptureLost?.()};next(){let e=this.count,t=this.commands[e]??=new gn;return t.dead=!1,t.leftOut=!1,this.count=e+1,t}captureGeometry(e){let t=e;if(t._captureTick===this.captureTick)return;t._captureTick=this.captureTick;let r=e.buffers;for(let o=0;o<r.length;o++)this._capture(r[o],e)}captureMaterialTextures(e){if(e._captureTick===this.captureTick)return;e._captureTick=this.captureTick;let t=e._textures;for(let r=0;r<t.length;r++)It.has(t[r])||this._capture(t[r].source,null);this.refreshMaterialBindings(e)}captureTail(e,t,r){let o=e.captures,s=t.buffers;for(let n=0;n<s.length;n++){let a=this._capture(s[n],t,!0);a&&o.push(a)}if(!r)return;let i=r._textures;for(let n=0;n<i.length;n++){if(It.has(i[n]))continue;let a=this._capture(i[n].source,null,!0);a&&o.push(a)}this.refreshMaterialBindings(r)}releaseTail(e){let t=e.captures,r=e.geometry,o=!1;for(let i=this.bodyCount;i<this.count&&!o;i++){let n=this.commands[i];o=n!==e&&n.geometry===r&&n.captures.length>0}let s=o||r._captureTick===this.captureTick;for(let i=0;i<t.length;i++){let n=t[i];if(--n.tailOwners>0||n.generation===this.captureTick){if(!s&&n.geometries){let a=n.geometries.indexOf(r);a>=0&&n.geometries.splice(a,1)}continue}this._unwatch(n),this._captures.delete(n.resource)}t.length=0}refreshMaterialBindings(e){e._lastTextureDirtyId!==wr&&(e._lastTextureDirtyId=wr,e._refreshTextureBindings())}_capture(e,t,r=!1){if(e instanceof or)return;let o=r?-1:this.captureTick,s=this._captures.get(e);return s===void 0?(s=new _n(e,o,t),this._captures.set(e,s),e.on("change",this._onCaptureResourceLost),t===null&&this._watchTexture(e)):(!r&&s.generation!==o&&(s.generation=o,s.geometries&&(s.geometries.length=0)),t&&s.geometries&&!s.geometries.includes(t)&&s.geometries.push(t)),r&&s.tailOwners++,s}_watchTexture(e){e.on("styleChange",this._onCaptureResourceLost),xn(e)&&wr++}_unwatch(e){let t=e.resource;t.off("change",this._onCaptureResourceLost),e.geometries===null&&t.off("styleChange",this._onCaptureResourceLost)}_dropCaptures(){for(let e of this._captures.values())this._unwatch(e);this._captures.clear()}clear(){for(let e=this.bodyCount;e<this.count;e++){let t=this.commands[e].captures;for(let r=0;r<t.length;r++)t[r].tailOwners=0;t.length=0}this.captureTick=++yn,this.count=0,this.bodyCount=0,this.dirtyId++}endBuild(){this.bodyCount=this.count;let e=this.captureTick;for(let t of this._captures.values())t.generation!==e&&(this._unwatch(t),this._captures.delete(t.resource))}touch(e){for(let t of this._captures.keys())t._gcLastUsed=e}releaseCaptures(){this.clear(),this._dropCaptures()}replayDirect(e,t,r){let o=t.drawCalls,{bindGroup:s}=r,i=Dl;for(let n=0;n<this.count;n++){let a=n*5,c=o[a+1];if(c===0||o[a]===0)continue;let l=this.commands[n];l.shader.groups[0]=l.globalBindGroup,l.shader.groups[1]=s,l.batchBindGroup&&(l.shader.groups[2]=l.batchBindGroup),i.geometry=l.geometry,i.shader=l.shader,i.state=l.state,i.topology=l.topology,i.size=o[a],i.instanceCount=c,i.start=o[a+2],i.baseVertex=o[a+3],i.firstInstance=o[a+4],e.draw(i)}i.geometry=null,i.shader=null,i.state=null}replay(e,t,r,o,s=0,i=this.count){let n=t.getGPUBuffer(r.drawCallsBuffer),{bindGroup:a}=o;for(let c=s;c<i;c++){let l=this.commands[c];if(l.dead){l.leftOut=!0;continue}l.shader.groups[0]=l.globalBindGroup,l.shader.groups[1]=a,l.batchBindGroup&&(l.shader.groups[2]=l.batchBindGroup),e.drawIndirect({geometry:l.geometry,shader:l.shader,state:l.state,topology:l.topology,indirectBuffer:n,indirectOffset:c*20})}}destroy(){this._destroyed||(this._destroyed=!0,this._dropCaptures(),this.onCaptureLost=void 0,this.count=0,this.commands=null)}};var Pl=/^[A-Za-z][A-Za-z0-9_]*$/,vn=["vec4<f32>","vec4<u32>","vec4<i32>"];function wn(e){let t=Object.keys(e);if(t.length===0)throw new Error("instanceData: no fields declared. Declare at least one, or leave the option out.");let r={};for(let a of t){let c=e[a];if(!Pl.test(a)||a.includes("__"))throw new Error(`instanceData: "${a}" is not a usable field name. Use letters, digits and single underscores, starting with a letter.`);if(!vn.includes(c.type))throw new Error(`instanceData: field "${a}" is "${c.type}". Use ${vn.join(", ")}.`);if(c.value?.length!==4)throw new Error(`instanceData: field "${a}" needs a value of four numbers.`);r[a]=c.type}let o=gs(r),s=new Uint32Array(o.size/4),i=new Float32Array(s.buffer),n={};for(let a of o.elements){let c=a.offset/4,{type:l,value:u}=e[a.name],h=l==="vec4<f32>"?i:s;n[a.name]=c;for(let d=0;d<4;d++)h[c+d]=u[d]}return{struct:r,offsets:n,stride:s.length,defaults:s,key:t.map(a=>`${a}:${e[a].type}`).join(",")}}var Il=()=>{},Tn=class extends Ss{layout;constructor(e,t,r){let o=wn(e),s=t+r;super({stride:o.stride,initialSize:s,indexKey:"_instanceStoreIndex",copier:Il}),this.layout=o,this.allocateBlock({_instanceStoreIndex:-1},s);let{defaults:i,stride:n}=o,a=this.u32Data;for(let c=t;c<s;c++)a.set(i,c*n)}};var Cn=class{items;count=0;dirty=!0;orderDirtyId=0;indices;renderableIndices;_sortKeys;_localIndices;_uidToLocal=new Map;_sortedCount=-1;_sortedKeys;_mergeIndices;_mergeKeys;_changes=new Uint8Array(0);_hasChanges=!1;_pending=[];_pendingCount=0;_orderForced=!1;_insertionSkip=0;_insertionBackoff=0;constructor(e,t=32){this.items=e,this.renderableIndices=new Uint32Array(t),this._sortKeys=new Float64Array(t),this._localIndices=new Uint32Array(t),this.indices=new Uint32Array(t),this._sortedKeys=new Float64Array(t),this._mergeIndices=new Uint32Array(t),this._mergeKeys=new Float64Array(t)}get orderForced(){return this._orderForced}indexOf(e){let t=this._uidToLocal.get(e);return t===void 0?-1:this.renderableIndices[t]}add(e,t,r){let o=this.count++;o>=this.renderableIndices.length&&this._grow(Math.max(this.renderableIndices.length*2,256)),this.renderableIndices[o]=t,this._sortKeys[o]=r,this._uidToLocal.set(e,o),this.dirty=!0,this._sortedCount>=0&&this._markPending(e,t)}remove(e){let t=this._uidToLocal.get(e);if(t===void 0)return;let r=this.renderableIndices[t],o=--this.count;if(t!==o){let s=this.renderableIndices[o],i=this._sortKeys[o],n=this._getUidAtLocal(o);this.renderableIndices[t]=s,this._sortKeys[t]=i,this._uidToLocal.set(n,t)}this._uidToLocal.delete(e),this.dirty=!0,this._sortedCount>=0&&(this._setChange(r,1),this._changes[r]&=-3)}updateKey(e,t){let r=this._uidToLocal.get(e);if(r!==void 0&&this._sortKeys[r]!==t&&(this._sortKeys[r]=t,this.dirty=!0,this._sortedCount>=0)){let o=this.renderableIndices[r];this._setChange(o,1),this._markPending(e,o)}}sort(){let e=this.count;if(e===0){this._resetOrder(0);return}this.dirty&&((this._sortedCount<0||this._orderForced||this._pendingCount>e>>1||!this._patchOrder())&&this._sortFull(),this.orderDirtyId++,this._orderForced=!1,this.dirty=!1)}sortForced(e){let t=this.count;if(t===0){this._resetOrder(0),this.orderDirtyId++;return}let r=!1;if(this._orderForced&&this._sortedCount===t&&!this._hasChanges&&(this._insertionSkip>0?this._insertionSkip--:r=this._insertionSort(e)),!r){let o=this.items,s=this._sortKeys,i=this.renderableIndices;for(let n=0;n<t;n++)s[n]=e(o[i[n]]);this._sortFull()}this._orderForced=!0,this.dirty=!1}clear(){this.orderDirtyId++,this.count=0,this._uidToLocal.clear(),this.dirty=!0,this._resetOrder(-1),this._orderForced=!1,this._insertionSkip=0,this._insertionBackoff=0}_sortFull(){let e=this.count,t=this._sortKeys,r=this._localIndices,o=this.renderableIndices,s=this.indices,i=this._sortedKeys;for(let n=0;n<e;n++)r[n]=n;r.subarray(0,e).sort((n,a)=>t[n]-t[a]);for(let n=0;n<e;n++){let a=r[n];s[n]=o[a],i[n]=t[a]}this.orderDirtyId++,this._resetOrder(e)}_insertionSort(e){let t=this.count,r=this.items,o=this.indices,s=this._sortedKeys;for(let a=0;a<t;a++)s[a]=e(r[o[a]]);let i=t*32,n=0;for(let a=1;a<t;a++){let c=s[a];if(s[a-1]<=c)continue;let l=o[a],u=a-1;do s[u+1]=s[u],o[u+1]=o[u],u--;while(u>=0&&s[u]>c);if(s[u+1]=c,o[u+1]=l,n+=a-1-u,n>i)return this._insertionBackoff=Math.min(64,Math.max(1,this._insertionBackoff*2)),this._insertionSkip=this._insertionBackoff,!1}return this._insertionBackoff=0,n>0&&this.orderDirtyId++,!0}_patchOrder(){let e=this.count,t=this._sortKeys,r=this.renderableIndices;this._changes.length<this.items.length&&this._growChanges(this.items.length);let o=this._changes,s=this._localIndices,i=0;for(let f=0;f<this._pendingCount;f++){let p=this._uidToLocal.get(this._pending[f]);if(p===void 0)continue;let g=r[p];(o[g]&2)!==0&&(o[g]&=-3,s[i++]=p)}i>1&&s.subarray(0,i).sort((f,p)=>t[f]-t[p]);let n=this.indices,a=this._sortedKeys,c=this._sortedCount,l=this._mergeIndices,u=this._mergeKeys,h=0,d=0,m=0;for(;;){for(;h<c&&(o[n[h]]&1)!==0;)h++;if(h<c&&(d===i||a[h]<=t[s[d]]))l[m]=n[h],u[m++]=a[h++];else if(d<i){let f=s[d++];l[m]=r[f],u[m++]=t[f]}else break}return m!==e?!1:(this.indices=l,this._mergeIndices=n,this._sortedKeys=u,this._mergeKeys=a,this._resetOrder(e),!0)}_markPending(e,t){this._setChange(t,2)&&(this._pending[this._pendingCount++]=e,this._pendingCount>this.renderableIndices.length&&this._resetOrder(-1))}_setChange(e,t){e>=this._changes.length&&this._growChanges(e+1);let r=this._changes,o=r[e];return(o&t)!==0?!1:(r[e]=o|t,this._hasChanges=!0,!0)}_growChanges(e){let t=new Uint8Array(Math.max(e,this._changes.length*2,256));t.set(this._changes),this._changes=t}_resetOrder(e){this._hasChanges&&(this._changes.fill(0),this._hasChanges=!1,this._pendingCount=0),this._sortedCount=e}_getUidAtLocal(e){let t=this.renderableIndices[e];return this.items[t].uid}_grow(e){let t=this.renderableIndices,r=this._sortKeys;this.renderableIndices=new Uint32Array(e),this._sortKeys=new Float64Array(e),this._localIndices=new Uint32Array(e),this.indices=new Uint32Array(e),this._sortedKeys=new Float64Array(e),this._mergeIndices=new Uint32Array(e),this._mergeKeys=new Float64Array(e),this.renderableIndices.set(t),this._sortKeys.set(r),this._resetOrder(-1)}};var Qr=new Uint32Array(0),Zr=new Uint32Array(0),Tr=-1,Sn=-2,Jr=64,Bl=60;function Dn(e,t){let r=Math.imul(e>>>0,2654435761)^Math.imul(e/4294967296>>>0,2246822507)^Math.imul(t,3266489909);return r^r>>>15}var Pn=class{view;drawDirtyId=0;lastDrawDirtyId=-1;lastOrderDirtyId=-1;rangesDirtyId=0;bit=0;commandList=new bn;drawData=new Is;gpuData;glData;_rowCommand=new Int32Array(0);_memberCounts=new Uint32Array(0);_left=new Uint8Array(0);_deadCount=0;_recordCount=0;_joining=new Uint32Array(64);_joiningCount=0;_firstEdited=1/0;_readDirtyId=-1;_alwaysRebuilt=!1;_kinds=new Int32Array(0);_kindsUsed=-1;_edited=!1;_quietFrames=0;_lastQuietTick=-1;_destroyed=!1;constructor(e){this.view=new Cn(e.items,e.initialCapacity),this.bit=e.bit,this.glData={indexTexture:null,indexStaging:null,lastVisibilityDirtyId:-1},this.gpuData={instanceBuffer:new Bs(e.label),bundleDirtyId:0},this.commandList.onCaptureLost=()=>{this.drawDirtyId++}}get records(){return this.glData.indexStaging??this.gpuData.instanceBuffer.data}isDrawStale(){return this.drawDirtyId!==this.lastDrawDirtyId||this._edited}nextBuild(e,t=!1){if(this._alwaysRebuilt=t,!t&&!this.isDrawStale()){let r=this.commandList;if(r.count===r.bodyCount||e===this._lastQuietTick||(this._lastQuietTick=e,++this._quietFrames<Bl))return!1;this.drawDirtyId++}return this._quietFrames=0,this._edited=!1,this.view.sort(),!0}isOrderStale(){return this.view.orderDirtyId!==this.lastOrderDirtyId}claimDrawBuilt(){this.lastDrawDirtyId=this.drawDirtyId,this.lastOrderDirtyId=this.view.orderDirtyId}claimDrawEmpty(){this.lastDrawDirtyId=this.drawDirtyId}add(e,t){let r=this._editable();this.view.add(e.uid,t,e._sortKey),r&&this._queueJoin(t),this._edited=!0}remove(e){this._editable()&&this._dropFromCommand(e._storeIndex),this.view.remove(e.uid),this._edited=!0}move(e){this._editable()&&this._dropFromCommand(e._storeIndex)&&this._queueJoin(this.view.indexOf(e.uid)),this._edited=!0}applyEdits(){this._edited&&(this._edited=!1,!(this.lastDrawDirtyId<0)&&(!this._editable()||!this._repack())&&(this._joiningCount=0,this.drawDirtyId++))}_editable(){let e=this.commandList;return this.drawDirtyId!==this.lastDrawDirtyId||e.count===0||this._alwaysRebuilt||this.view.orderForced?!1:(this._readDirtyId!==e.dirtyId&&this._readBuild(),!0)}_readBuild(){let e=this.commandList,t=e.count,r=this.drawData.drawCalls,o=this.records,s=this.view.count,i=t+Jr;this._memberCounts.length<i&&(this._memberCounts=new Uint32Array(i*2),this._left=new Uint8Array(i*2));let n=this._memberCounts;this._left.fill(0);let a=this._rowCommand.fill(Tr);for(let c=0;c<t;c++){let l=r[c*5+4],u=c+1<t?r[(c+1)*5+4]:s;n[c]=u-l;for(let h=l;h<u;h++){let d=o[h];d>=a.length&&(a=this._growRows(d+1)),a[d]=c}}this._recordCount=s,this._deadCount=0,this._joiningCount=0,this._firstEdited=1/0,this._kindsUsed=-1,this._readDirtyId=e.dirtyId}_growRows(e){let t=Math.min(this._rowCommand.length*2,this.view.items.length+1),r=new Int32Array(Math.max(e,t,256)).fill(Tr);return r.set(this._rowCommand),this._rowCommand=r}_queueJoin(e){if(this._joiningCount===this._joining.length){if(this._joiningCount>=this.view.items.length){this._joiningCount=0,this.drawDirtyId++;return}let t=new Uint32Array(this._joining.length*2);t.set(this._joining),this._joining=t}this._joining[this._joiningCount++]=e}_dropFromCommand(e){let t=this._rowCommand;if(e<0||e>=t.length)return!1;let r=t[e];if(r<0)return!1;if(t[e]=Tr,this._left[r]=1,r<this._firstEdited&&(this._firstEdited=r),--this._memberCounts[r]>0)return!0;let o=this.commandList;return r>=o.bodyCount?o.releaseTail(o.commands[r]):++this._deadCount*2>o.bodyCount&&this.drawDirtyId++,!0}_repack(){let e=this.view,t=e.items,r=this.bit,o=this._joining,s=this._rowCommand,i=this._firstEdited,n=0;for(let y=0;y<this._joiningCount;y++){let C=t[o[y]];if(!C||(C._lastRenderPass&r)===0)continue;let S=C._storeIndex;if(S>=s.length&&(s=this._growRows(S+1)),s[S]!==Tr)continue;let D=C._passCache[r];if(!D)return!1;let M=this._find(C,D);if(M<0&&(M=this._record(C,D),M<0))return!1;this._memberCounts[M]++===0&&M<this.commandList.bodyCount&&this._deadCount--,s[S]=Sn-M,o[n++]=S,M<i&&(i=M)}this._joiningCount=0,this._firstEdited=1/0;let a=this.commandList,c=a.bodyCount,l=this._memberCounts,u=a.count;for(;a.count>c&&l[a.count-1]===0;)a.count--;let h=a.count;if(i===1/0)return!0;i>h&&(i=h);let d=e.count;Qr.length<d&&(Qr=new Uint32Array(Math.ceil(d*1.5))),Zr.length<h&&(Zr=new Uint32Array(h*2));let m=Qr,f=Zr,p=this.records,g=this._recordCount,_=a.commands,w=this.drawData.drawCalls,v=this._left,x=w[i*5+4],b=x,T=!1;for(let y=i;y<h;y++){let C=_[y],S=l[y],D=w[y*5+4],M=y+1<u?w[(y+1)*5+4]:g;if(w[y*5+4]=b,w[y*5+1]=S,v[y]===0)for(let B=D;B<M;B++)m[b++]=p[B];else{v[y]=0;for(let B=D;B<M;B++){let A=p[B];s[A]>=0&&(m[b++]=A)}}f[y]=b,b=w[y*5+4]+S,C.leftOut&&S>0&&y<c&&(T=!0,C.leftOut=!1),C.dead=S===0}if(b!==d)return!1;for(let y=0;y<n;y++){let C=o[y],S=Sn-s[C];s[C]=S,m[f[S]++]=C}let P=m.subarray(x,d),I=this.glData;if(I.indexStaging){let y=I.indexTexture;y.ensureCapacity(d),p.length<y.data.length&&(I.indexStaging=new Uint32Array(y.data.length),I.indexStaging.set(p.subarray(0,x))),I.indexStaging.set(P,x),I.lastVisibilityDirtyId=-1}else{if(d>x){let y=this.gpuData.instanceBuffer,C=y.ensureSize(d);C!==p&&C.set(p.subarray(0,x)),C.set(P,x),y.upload(d,C!==p?0:x)}T&&this.gpuData.bundleDirtyId++}return this._recordCount=d,this.rangesDirtyId++,!0}_find(e,t){this._kindsUsed<0&&this._indexKinds();let r=this._kinds,o=r.length-1,s=this.commandList.commands[0].batchBindGroup?e.material._textureSetId:0;for(let i=Dn(t.batchKey,s)&o;;i=i+1&o){let n=r[i];if(n===0)return-1;if(this._fits(n-1,e,t))return n-1}}_indexKinds(){let e=this.commandList.count,t=256;for(;t<(e+Jr)*2;)t*=2;this._kinds.length===t?this._kinds.fill(0):this._kinds=new Int32Array(t),this._kindsUsed=0;for(let r=0;r<e;r++)this._indexKind(r)}_indexKind(e){let t=this._kinds,r=t.length-1,o=this.commandList.commands[e],s=Dn(o.batchKey,o.textureSetId)&r;for(;t[s]!==0;)s=s+1&r;t[s]=e+1,++this._kindsUsed*2>t.length&&(this._kindsUsed=-1)}_fits(e,t,r){let o=this.commandList,s=o.commands[e];if(r.batchKey!==s.batchKey||e>=o.bodyCount&&this._memberCounts[e]===0)return!1;let i=t.geometry._geometryAtlasAllocation;if(s.geometry!==(i?i.atlas.geometry:t.geometry))return!1;if(i){let a=this.drawData.drawCalls;if(a[e*5]!==i.indexCount||a[e*5+2]!==i.firstIndex)return!1}let n=s.batchBindGroup;return n?s.merged?s.textureSetId===t.material._textureSetId:n===t.material._getBindGroup():!0}_record(e,t){let r=this.commandList,o=r.commands,s=r.bodyCount;for(;s<r.count&&this._memberCounts[s]>0;)s++;if(s===r.count){if(s-r.bodyCount===Jr)return-1;r.next(),this._memberCounts[s]=0,this.drawData.ensureCapacity(s+1)[s*5+4]=this._recordCount}let i=this.glData.indexStaging!==null,n=o[0].batchBindGroup!==void 0,a=e.material,c=e.geometry._geometryAtlasAllocation,l=c?c.atlas.geometry:e.geometry,u=o[s];r.captureTail(u,l,n?a:null),u.geometry=l,u.shader=t.shader,u.globalBindGroup=o[0].globalBindGroup,u.batchBindGroup=n?i?a._getMergedBindGroup():a._getBindGroup():void 0,u.state=os(t.batchKey,t.state),u.topology=t.topology,u.batchKey=t.batchKey,u.textureSetId=n?a._textureSetId:0,u.merged=n&&i,u.dead=!1,u.leftOut=!1;let h=this.drawData.drawCalls;return h[s*5]=c?c.indexCount:l.indexCount||l.indexBuffer.data.length,h[s*5+2]=c?c.firstIndex:0,h[s*5+3]=c&&!i?c.baseVertex:0,this._kindsUsed>=0&&this._indexKind(s),this._quietFrames=0,s}unload(){this._destroyed||(this.commandList.releaseCaptures(),this.drawDirtyId++,this.gpuData.bundleDirtyId++,this.gpuData.instanceBuffer.unload(),this.glData.indexTexture?.unload())}destroy(){this._destroyed||(this._destroyed=!0,this.gpuData.instanceBuffer.destroy(),this.glData.indexTexture?.destroy(),this.glData.indexTexture=null,this.glData.indexStaging=null,this.view=null,this.commandList.destroy(),this.drawData.destroy())}};var Ml=new Float32Array(4),In=class{uid=0;_sortKey=0;_storeIndex=0;_batchDirty=!0;_lastRenderPass=0;_lastDescriptorDirtyId=-1;skeleton=void 0;_passCache={};geometry;material;receiveShadow=!0;billboardMode="none";_worldVisible=1;_batch;_boundingSphere=null;constructor(e,t,r){this.uid=e,this._storeIndex=t,this._batch=r}get boundingSphere(){let e=this._boundingSphere||=new re,t=this._batch.storeBuffer,r=t.boundingSpheres,o=this._storeIndex*4;if(!t.writesSpheres||r===null){let s=this.geometry;if(s===void 0)return e.makeEmpty();r=Ml,o=0,Ds(r,0,t.data,this._storeIndex*24,s,0)}return e.center.set(r[o],r[o+1],r[o+2]),e.radius=r[o+3],e}destroy(){this._batch=null}};var Rl=0,Bn=new Y,Al={worldTransform:Bn,_worldVisible:1},Cr=class{uid=++Rl;items;storeBuffer;drawLists=Object.create(null);instanceStoreBuffer=null;_batchWorldMatrixIndex=0;renderData;isUserBatch;_dirtyIndices=null;_dirtyCount=0;_editsPending=!1;destroyed=!1;_visibilityDirtyId=0;_cull="off";_lastStoreBufferVersion=0;_baseIndex=0;_matrices=null;_instanceData=null;constructor(e){this.renderData=e.renderData??Al,this.storeBuffer=new Ps;let t={_storeIndex:-1};if(this._batchWorldMatrixIndex=this.storeBuffer.allocateBlock(t,1),e.items!==void 0)this.items=e.items,this._baseIndex=0,this.isUserBatch=!1;else{let r=e.size,o={_storeIndex:-1};this._baseIndex=this.storeBuffer.allocateBlock(o,r);let s=[],i=new Uint32Array(r);for(let n=0;n<r;n++)s.push(new In(n,this._baseIndex+n,this)),i[n]=n;this.storeBuffer.writeVisibilityRange(this._baseIndex,r,1),this.items=s,this._dirtyIndices=i,this._dirtyCount=r,this.isUserBatch=!0,e.instanceData&&(this.instanceStoreBuffer=new Tn(e.instanceData,this._baseIndex,r))}this.writeBatchWorldMatrix(Bn)}writeBatchWorldMatrix(e){let t=this._batchWorldMatrixIndex,r=this.storeBuffer.fl64Data,o=e.elements64,s=t*12;r[s]=o[0],r[s+1]=o[1],r[s+2]=o[2],r[s+3]=o[3],r[s+4]=o[4],r[s+5]=o[5],r[s+6]=o[6],r[s+7]=o[7],this.storeBuffer.markDirty(t)}setMatrixAt(e,t){let r=this._baseIndex+e,o=this.storeBuffer.fl64Data,s=t.elements64,i=r*12;o[i]=s[0],o[i+1]=s[1],o[i+2]=s[2],o[i+3]=s[3],o[i+4]=s[4],o[i+5]=s[5],o[i+6]=s[6],o[i+7]=s[7],this.storeBuffer.markDirty(r),this._writeSlotSphere(e)}_writeSlotSphere(e){let t=this.storeBuffer;if(!t.writesSpheres)return;let r=this.items[e].geometry;if(r===void 0)return;let o=this._baseIndex+e;t.writeBoundingSphere(o,t.data,o*24,r,0)}get matrices(){return this._matrices??=new pn(this,this._baseIndex)}get instanceData(){if(this._instanceData)return this._instanceData;let e=this.instanceStoreBuffer;if(!e)throw new Error("instanceData: this batch has no instance data. Declare the fields in the instanceData option.");return this._instanceData=new fn(e,this._baseIndex,this.items.length)}setInstanceDataAt(e,t,r,o,s,i){let n=this.instanceStoreBuffer,a=n?.layout.offsets[t];if(!n||a===void 0){let d=n?`It declares: ${Object.keys(n.layout.offsets).join(", ")}.`:"It declares none.";throw new Error(`setInstanceDataAt: this batch has no instanceData field "${t}". ${d}`)}let{layout:c}=n,l=this._baseIndex+e,u=l*c.stride+a,h=c.struct[t]==="vec4<f32>"?n.data:n.u32Data;h[u]=r,h[u+1]=o,h[u+2]=s,h[u+3]=i,n.markDirty(l)}setGeometryAt(e,t){let r=this.items[e];r.geometry=t,this._writeSlotSphere(e),r._batchDirty||(r._batchDirty=!0,this._dirtyIndices[this._dirtyCount++]=e)}setMaterialAt(e,t){let r=this.items[e];if(r.material=t,r._lastDescriptorDirtyId=-1,r._batchDirty||(r._batchDirty=!0,this._dirtyIndices[this._dirtyCount++]=e),t._materialIndex!==-1){let o=this._baseIndex+e;this.storeBuffer.u32Data[o*24+17]=t._materialIndex,this.storeBuffer.markDirty(o)}}invalidate(e){let t=this.items[e];t._batchDirty||(t._batchDirty=!0,this._dirtyIndices&&(this._dirtyIndices[this._dirtyCount++]=e))}setVisibleAt(e,t){let r=this.items[e],o=t?1:0;r._worldVisible!==o&&(r._worldVisible=o,this.storeBuffer.writeVisibility(this._baseIndex+e,o),this._visibilityDirtyId++)}getVisibleAt(e){return this.items[e]._worldVisible===1}setPassesAt(e,t){let r=this.items[e],o=r._lastRenderPass,s=t&~o,i=o&~t,n=i;for(;n;){let a=n&-n,c=this.drawLists[a];c.remove(r),c.view.count===0&&(c.drawDirtyId++,c.commandList.releaseCaptures()),n^=a}for(n=s;n;){let a=n&-n,c=this.drawLists[a];c||(c=this.drawLists[a]=new Pn({items:this.items,label:`pass_${a}`,bit:a})),c.add(r,e),n^=a}r._lastRenderPass=t,s|i&&(this._editsPending=!0),s&&!r._batchDirty&&(r._batchDirty=!0,this._dirtyIndices&&(this._dirtyIndices[this._dirtyCount++]=e))}get cull(){return this._cull}set cull(e){e!==this._cull&&(this._cull=e,this._visibilityDirtyId++,this.storeBuffer.writesSpheres&&this.storeBuffer.enableSphereWrites(!1))}_ensureSpheres(){let e=this.storeBuffer;e.writesSpheres||(e.enableSphereWrites(!0),this._sweepSpheres())}_sweepSpheres(){if(this.destroyed)return;let e=this.storeBuffer,t=e.data,r=this.items;for(let o=0;o<r.length;o++){let s=r[o];if(s===null)continue;let i=s._storeIndex,n=s.geometry;i<0||n===void 0||e.writeBoundingSphere(i,t,i*24,n,s._morph?n._morphBoundsExpansion:0)}}applyEdits(){if(this._editsPending){this._editsPending=!1;for(let e in this.drawLists)this.drawLists[e].applyEdits()}}invalidateDrawCaches(){for(let e in this.drawLists)this.drawLists[e].drawDirtyId++}invalidateBundleCaches(){for(let e in this.drawLists)this.drawLists[e].gpuData.bundleDirtyId++}unload(){if(!this.destroyed){this.storeBuffer.unload(),this.instanceStoreBuffer?.unload();for(let e in this.drawLists)this.drawLists[e].unload()}}destroy(){if(!this.destroyed){this.destroyed=!0,this.storeBuffer.destroy(),this.instanceStoreBuffer?.destroy(),this.instanceStoreBuffer=null;for(let e in this.drawLists)this.drawLists[e].destroy();if(this.drawLists=null,this.isUserBatch)for(let e of this.items)e.destroy();this._dirtyIndices=null,this._matrices?.destroy(),this._matrices=null,this._instanceData?.destroy(),this._instanceData=null}}};var Mn=class{data;_buffer=null;_bufferResource=null;_boneCount=0;_tick=0;bufferVersion=0;_texture=null;_textureSource=null;_retiredBuffers=[];_slotWorldIds=[];_addCount=0;_changed=!1;constructor(e={}){let t=e.initialBoneCapacity??256;this.data=new Float32Array(Or(t*12))}get buffer(){return this._buffer??=new or({data:this.data,usage:ve.STORAGE|ve.COPY_DST|ve.COPY_SRC,label:"BonePit",shrinkToFit:!1})}get bufferResource(){return this._bufferResource??=new Nt({buffer:this.buffer})}get texture(){return this._texture||this._initTexture()}_initTexture(){let{width:e,height:t}=Vr(this.data.length);return this._textureSource=new qo({resource:this.data,width:e,height:t,format:"rgba32float",scaleMode:"nearest",alphaMode:"no-premultiply-alpha"}),this._texture=new Z({source:this._textureSource}),this._texture}clear(){this._boneCount=0,this._addCount=0,this._tick++}add(e){if(e._bonePitTick===this._tick)return e._bonePitIndex;e._bonePitTick=this._tick;let t=this._boneCount,r=this._addCount++;return this._boneCount+=e.jointCount,e._bonePitIndex=t,!this._changed&&this._slotWorldIds[r]===e._worldId||(this._changed=!0,this._slotWorldIds[r]=e._worldId,this._ensureCapacity(this._boneCount),this.data.set(e.worldMatrix,t*12)),t}update(){if(this._slotWorldIds.length!==this._addCount&&(this._slotWorldIds.length=this._addCount),!this._changed||(this._changed=!1,this._boneCount===0))return;let e=this._boneCount*12;this._buffer?.update(e*4,0),this._textureSource&&ps(this._textureSource,0,e)}_ensureCapacity(e){let t=e*12;if(t<=this.data.length)return;let r=this.data.length;for(;r<t;)r*=2;r=Or(r);let o=new Float32Array(r);if(o.set(this.data),this.data=o,this._buffer&&(this._retiredBuffers.push(this._buffer),this._buffer=null,this._bufferResource=null),this.bufferVersion++,this._textureSource){let{width:s,height:i}=Vr(this.data.length);this._textureSource.resource=this.data,(this._textureSource.width!==s||this._textureSource.height!==i)&&this._textureSource.resize(s,i),this._textureSource.update()}}_freeRetired(){for(let e=0;e<this._retiredBuffers.length;e++)this._retiredBuffers[e].destroy();this._retiredBuffers.length=0}unload(){this.data&&(this._buffer?.unload(),this._textureSource?.unload(),this._freeRetired())}destroy(){this.data&&(this._bufferResource?.destroy(!1),this._buffer?.destroy(),this._freeRetired(),this._texture?.destroy(!0),this.data=null,this._slotWorldIds=null,this._buffer=null,this._bufferResource=null,this._texture=null,this._textureSource=null)}};var Rn=.01,An=e=>e>0?e*e:0,Fn=e=>{let t=e>Rn?e:Rn,r=t*t;return r*r},Ln=(e,t,r)=>{let o=-r[8],s=-r[9],i=-r[10],n=1/Math.sqrt(o*o+s*s+i*i);e[t+8]=o*n,e[t+9]=s*n,e[t+10]=i*n},Fl=(e,t,r)=>{let o=e.worldTransform.elements;if(t[r]=o[12],t[r+1]=o[13],t[r+2]=o[14],We(t,r+4,e.color,e.intensity),e.type==="directional")t[r+3]=0,t[r+7]=0,Ln(t,r,o);else if(e.type==="point"){t[r+3]=1;let s=e;t[r+7]=An(s.range),t[r+15]=Fn(s.radius)}else if(e.type==="spot"){t[r+3]=2;let s=e;t[r+7]=An(s.range),t[r+15]=Fn(s.radius),Ln(t,r,o);let i=s.coneAngle*Wt;t[r+11]=Math.cos(i),t[r+12]=Math.cos(i*(1-s.penumbra))}t[r+13]=e._shadowDataIndex,t[r+14]=Fs(e)},En=class{data=new Float32Array(512);_count=0;get count(){return this._count}reset(){this._count=0}add(e){Fl(e,this.data,this._count*16),this._count++}};var kn={r8unorm:[1,1],r8uint:[1,1],r8sint:[1,1],rg8unorm:[2,1],rg8uint:[2,1],rg8sint:[2,1],rgba8unorm:[8,1],"rgba8unorm-srgb":[8,1],rgba8uint:[4,1],rgba8sint:[4,1],bgra8unorm:[8,1],"bgra8unorm-srgb":[8,1],r16uint:[2,2],r16sint:[2,2],r16float:[2,2],rg16uint:[4,2],rg16sint:[4,2],rg16float:[4,2],rgba16uint:[8,2],rgba16sint:[8,2],rgba16float:[8,2],r32uint:[4,4],r32sint:[4,4],r32float:[4,4],rg32uint:[8,4],rg32sint:[8,4],rg32float:[8,4],rgba32uint:[16,4],rgba32sint:[16,4],rgba32float:[16,4],rgb10a2unorm:[8,4],rg11b10ufloat:[8,4]};function On(e,t,r){let o,s=1/0;if(r.type===De.WEBGPU){let n=r.gpu.device.limits;o=n.maxColorAttachments,s=n.maxColorAttachmentBytesPerSample}else{let n=r.gl;o=Math.min(n.getParameter(n.MAX_DRAW_BUFFERS),n.getParameter(n.MAX_COLOR_ATTACHMENTS))}if(t.length>o)throw new Error(`RenderGraph: pass "${e}" attaches ${t.length} colour textures, over this GPU's limit of ${o}: ${t.map((n,a)=>n.label??`attachment ${a}`).join(", ")}. Each scene output adds one to the scene passes, so list fewer.`);let i=0;for(let n=0;n<t.length;n++){let a=kn[t[n].format];a&&(i=Math.ceil(i/a[1])*a[1]+a[0])}if(i>s){let n=t.map((a,c)=>{let{label:l,format:u}=a;return`${l??`attachment ${c}`} (${u}, ${kn[u]?.[0]??"?"} bytes)`});throw new Error(`RenderGraph: pass "${e}" needs ${i} bytes per pixel for its colour textures, over WebGPU's limit of ${s}: ${n.join(", ")}. Give scene outputs smaller formats or list fewer. rgba8unorm counts 8 bytes, the same as rgba16float; rg16float counts 4, rg8unorm 2 and r8unorm 1.`)}}var Vn=class{_graph;_current=null;_targetColor;_targetDepth;constructor(e){this._graph=e}get targetColor(){return this._mustBeInSetup("targetColor"),this._targetColor}get targetDepth(){return this._mustBeInSetup("targetDepth"),this._targetDepth}get defaultColor(){return this._graph.defaultColor}get defaultDepth(){return this._graph.defaultDepth}getSceneOutput(e){return this._graph.getSceneOutput(e)}writeColor(e){return this._mustBeInSetup("writeColor").accesses.push({handle:e,mode:"write_attachment"}),e}writeDepth(e){return this._mustBeInSetup("writeDepth").accesses.push({handle:e,mode:"write_attachment"}),e}produce(e){return this._mustBeInSetup("produce").accesses.push({handle:e,mode:"produce"}),e}readDepthAttachment(e){return this._mustBeInSetup("readDepthAttachment").accesses.push({handle:e,mode:"read_attachment"}),e}get globalTextureBindings(){return this._graph.globalTextureBindings}sample(e,t){let r=this._mustBeInSetup("sample");if(t.styleSlot!==void 0&&e._kind==="depth")throw new Error("PassBuilder.sample: a depth handle binds as a depth view, which has no sampler to bind beside it");return r.accesses.push({handle:e,mode:"sample",binding:t}),e}read(e){return this._mustBeInSetup("read").accesses.push({handle:e,mode:"read"}),e}sideEffect(){this._mustBeInSetup("sideEffect").hasSideEffect=!0}createColor(e={}){return this._mustBeInSetup("createColor"),this._graph.createColor(e)}createDepth(e={}){return this._mustBeInSetup("createDepth"),this._graph.createDepth(e)}_beginPass(e,t){if(this._current=e,t?.renderTexture){let r=this._graph._cameraTarget(t);this._targetColor=r.color,this._targetDepth=r.depth}else this._targetColor=this._graph.sceneColor,this._targetDepth=this._graph.sceneDepth}_endPass(){this._current=null}_mustBeInSetup(e){if(!this._current)throw new Error(`PassBuilder.${e}: called outside a pass.setup()`);return this._current}};var Un=class{_targets=Object.create(null);_ownedKeys=new Set;get(e){let t=this._renderTargetKey(e);return this._targets[t]||(this._targets[t]=this._createRenderTarget(e),this._ownedKeys.add(t)),this._targets[t]}addToCache(e,t){let r=this._renderTargetKey(e);this._targets[r]=t,this._ownedKeys.delete(r)}reset(){this._releaseOwned();for(let e in this._targets)delete this._targets[e]}destroy(){this.reset()}_releaseOwned(){for(let e of this._ownedKeys)this._targets[e].destroy();this._ownedKeys.clear()}_createRenderTarget(e){let t={colorAttachments:[]};if(e.colors)for(let r=0;r<e.colors.length;r++)t.colorAttachments[r]={texture:e.colors[r].texture,storeOp:"store"};if(t.colorAttachments.length===0&&!e.depth)throw new Error("RenderTargetCache: cannot build a render target with no color or depth attachment");return e.depth&&(t.depthStencilAttachment={texture:e.depth.texture,depthReadOnly:e.depthReadOnly}),new Qo(t)}_renderTargetKey(e){let t=[];if(e.colors)for(let r=0;r<e.colors.length;r++)t.push(e.colors[r].texture.uid);return e.depth&&t.push(`depth${e.depth.texture.uid}${e.depthReadOnly?"_ro":""}`),t.join("_")}};var Sr="depth24plus-stencil8",Ll=new lt,El={target:null,flipY:!1,frame:null},eo={},to=[{texture:Z.EMPTY.source}],ro={texture:Z.EMPTY.source},Dr={target:null,viewport:new lt,colorSource:null,depthSource:null};function oo(e,t,r){return r.x=Math.round(e.x*t),r.y=Math.round(e.y*t),r.width=Math.max(1,Math.round(e.width*t)),r.height=Math.max(1,Math.round(e.height*t)),r}var Gn=class{_resources=[];_passes=[];_builder;_renderTargetCache=new Un;_defaultCacheKey={colors:[{texture:Z.EMPTY.source}],depth:{texture:Z.EMPTY.source}};_defaultCacheKeyReadOnlyDepth={colors:this._defaultCacheKey.colors,depth:this._defaultCacheKey.depth,depthReadOnly:!0};_cameraTargets=new Map;_sceneDrawTarget=null;_camerasSeen=new Set;_cameraTargetColors=new Set;sceneColor;get sceneIsLinear(){let e=this._sceneColorOptions?.format;return e!==void 0&&Mt(e)}sceneDepth;sceneOutputs;resolution=1;_sceneOutputsByName=new Map;_clearValueById=Object.create(null);_sceneColorOptions;defaultColor;defaultDepth;_lastColorUid=-1;_lastDepthUid=-1;_lastWidth=-1;_lastHeight=-1;_activePasses=[];_acquireAt=[];_releaseAt=[];_firstUseByResId=new Int32Array(0);_lastUseByResId=new Int32Array(0);_firstWriterByResId=new Int32Array(0);_lastWriterByResId=new Int32Array(0);_lastWrittenHandleByResId=[];_depthResolveByResId=[];_depthResolvedAtByResId=new Int32Array(0);_resolveTick=0;_limitsChecked=!1;_resolveCandidates=[];_resolveStack=[];_savedBind;_bindOptions={target:null,clear:Ne.NONE,frame:void 0,flipY:!1};_destroyed=!1;globalTextureBindings;constructor(e){this.globalTextureBindings=e.globalTextureBindings,this.defaultColor=this.importColor(e.defaultColor),this.defaultDepth=this.importDepth(e.defaultDepth);let t=e.sceneColor;if(this.sceneColor=t?this.createColor(t):this.defaultColor,this.sceneDepth=e.sceneDepth?this.createDepth(e.sceneDepth):this.defaultDepth,this._sceneColorOptions=t??null,this.sceneOutputs=e.sceneOutputs??[],this.sceneOutputs.length>0){if(!t)throw new Error("RenderGraph: sceneOutputs need a sceneColor. The scene passes attach each output beside the scene colour, and the screen can't hold extra attachments, so give the graph a `sceneColor` and `sceneDepth`, as createDefaultGraph3D does whenever a pass requires an output.");for(let r of this.sceneOutputs){ss(r);let o=this.createColor({width:t.width,height:t.height,antialias:t.antialias,format:r.format,scaleMode:r.format.includes("int")?"nearest":void 0,label:r.name});this._sceneOutputsByName.set(r.name,{output:r,color:o}),r.clearValue&&(this._clearValueById[o._id]=r.clearValue)}}this._builder=new Vn(this)}getSceneOutput(e){let t=this._sceneOutputsByName.get(e.name);if(!t)throw new Error(`RenderGraph.getSceneOutput: this graph doesn't attach '${e.name}'. List it in the pass's \`requiredOutputs\`, so the view attaches it. A custom graph builder forwards \`options.passes\` to createDefaultGraph3D, or gives the output to its RenderGraph's \`sceneOutputs\` option.`);return t.color}hasSceneOutput(e){let t=this._sceneOutputsByName.get(e.name);return t!==void 0&&is(t.output,e)}importColor(e){return this._importResource("color",e)}importDepth(e){return this._importResource("depth",e)}createColor(e={}){let t=e.format??this._sceneColorOptions?.format;return this._createTransient("color",this._describe("color",{...e,format:t}))}createDepth(e={}){return this._createTransient("depth",this._describe("depth",e))}_cameraTarget(e){if(!e.renderTexture)throw new Error("RenderGraph._cameraTarget: this camera has no renderTexture.");let t=this._cameraTargets.get(e);if(t)return t;let r={width:0,height:0,format:this._cameraTargetFormat(e),label:"cameraTarget"},o={width:0,height:0,format:Sr,label:"cameraTargetDepth"},s=i=>{let{frame:n,source:a}=e.renderTexture;return i.width=Math.max(1,Math.round(n.width*a.resolution)),i.height=Math.max(1,Math.round(n.height*a.resolution)),i};return t={color:this._createTransient("color",()=>(r.format=this._cameraTargetFormat(e),r.antialias=e.renderTexture.source.antialias,s(r))),depth:this._createTransient("depth",()=>(o.antialias=e.renderTexture.source.antialias,s(o))),texture:this._importResource("color",()=>e.renderTexture),draw:null},this._cameraTargetColors.add(t.color._id),this._cameraTargets.set(e,t),t}_cameraTargetFormat(e){return this.sceneIsLinear?this._sceneColorOptions.format:e.renderTexture.source.format}_drawTarget(e,t){let r=e?.renderTexture?this._cameraTarget(e):null,o=this._resources[(r?.color??this.sceneColor)._id],s=this._resources[(r?.depth??this.sceneDepth)._id],i=this._liveSource(o,t),n=this._liveSource(s,t),a=r?r.draw:this._sceneDrawTarget;if(a===null||a.colorSource!==i||a.depthSource!==n){i&&(to[0].texture=i),n&&(ro.texture=n),eo.colors=i?to:void 0,eo.depth=n?ro:void 0;let l=this._renderTargetCache.get(eo);to[0].texture=Z.EMPTY.source,ro.texture=Z.EMPTY.source,a===null?(a={target:l,viewport:new lt,colorSource:i,depthSource:n},r?r.draw=a:this._sceneDrawTarget=a):(a.target=l,a.colorSource=i,a.depthSource=n)}let c=(o.kind==="transient"?o.texture:null)??(s.kind==="transient"?s.texture:null);return c?oo(c.frame,c.source.resolution,a.viewport):a.viewport.copyFrom(t.viewport),a}get passes(){let e=[];for(let t=0;t<this._passes.length;t++)e.push(this._passes[t].pass);return e}setViewportUvScale(e,t,r){let o=Xt.getOptimalSize(e,t);r.x=e/o.width,r.y=t/o.height}sceneViewport(e,t){let r=this._sceneColorOptions;return r?(t.x=0,t.y=0,this._contentSize(r,this.resolution,e,t)):t.copyFrom(e.viewport)}_contentSize(e,t,r,o){let s=r.defaultTarget.colorTexture.source.resolution,i=e.width??r.viewport.width/s,n=e.height??r.viewport.height/s;return o.width=Math.max(1,Math.round(i*t)),o.height=Math.max(1,Math.round(n*t)),o}_describe(e,t){let r=e==="depth",o=t.scaleMode??(r?"nearest":void 0),s={width:0,height:0,format:Sr,autoGenerateMipmaps:t.autoGenerateMipmaps??!1,label:t.label??(r?"depthTransient":"colorTransient")};return o&&(s.scaleMode=o),t.antialias&&(s.antialias=!0),i=>{let n=typeof t.resolution=="number"?t.resolution:this.resolution;return this._contentSize(t,n,i,s),s.format=t.format??(r?Sr:i.defaultTarget.colorTexture.source.format??"bgra8unorm"),s}}addPass(e){let t={accesses:[],hasSideEffect:!1};this._passes.push({pass:e,record:t,dependsOn:[],isAnchored:!1,attachments:null,colorHandles:[],depthHandle:null,sampleAccesses:[],lastSampleSourceUids:[],cachedTarget:null,candidateTick:0,neededTick:0,copyCameras:[],finishedColors:[],depthResolves:[],resolvesColor:!1}),this._builder._beginPass(t,e.camera);try{e.setup(this._builder)}finally{this._builder._endPass()}return e}compile(){this._limitsChecked=!1;for(let o=0;o<this._passes.length;o++){let s=this._passes[o];s.dependsOn.length=0,s.isAnchored=s.record.hasSideEffect,s.attachments=null,s.colorHandles.length=0,s.depthHandle=null,s.sampleAccesses.length=0,s.lastSampleSourceUids.length=0,s.cachedTarget=null}let e=Object.create(null),t=Object.create(null);for(let o=0;o<this._passes.length;o++){let s=this._passes[o],i=s.record.accesses,n=!1,a=!1;for(let l=0;l<i.length;l++){let u=i[l],h=u.handle._id;if(u.mode==="write_attachment"||u.mode==="produce"){let d=e[h]??(e[h]=[]),m=d[d.length-1];m&&m!==s&&!s.dependsOn.includes(m)&&s.dependsOn.push(m),d.push(s),(this._resources[h].kind==="imported"||this._cameraTargetColors.has(h))&&(s.isAnchored=!0)}else{for(let m=0;m<i.length;m++){let f=i[m];if(m!==l&&(f.mode==="write_attachment"||f.mode==="produce")&&f.handle._id===h)throw new Error(`RenderGraph.compile: pass "${s.pass.name}" both writes and reads (mode=${u.mode}) the same resource (id ${h}). A texture can only be one of (writable attachment) or (sampled / read-only) within a single pass.`)}let d=e[h];if(d)for(let m=0;m<d.length;m++){let f=d[m];f!==s&&!s.dependsOn.includes(f)&&s.dependsOn.push(f)}u.mode==="sample"&&(s.sampleAccesses.push(u),s.lastSampleSourceUids.push(-1),u.handle._kind==="depth"&&this._resources[h].kind==="transient"&&this._ensureDepthResolve(u.handle))}if(u.mode==="write_attachment")n=!0,u.handle._kind==="color"?s.colorHandles.push(u.handle):s.depthHandle=u.handle;else if(u.mode==="read_attachment")n=!0,s.depthHandle=u.handle,a=!0;else continue;this._resources[h].kind==="transient"&&(t[h]??=s)}if(!n)continue;let c={};if(s.colorHandles.length>0){let l=[];for(let u=0;u<s.colorHandles.length;u++)l.push({texture:Z.EMPTY.source});c.colors=l}s.depthHandle!==null&&(c.depth={texture:Z.EMPTY.source},a&&(c.depthReadOnly=!0)),s.attachments=c}let r=this.globalTextureBindings.opaqueDepth.group;for(let o=0;o<this._passes.length;o++){let s=this._passes[o];for(let i=0;i<s.sampleAccesses.length;i++){let n=s.sampleAccesses[i],a=t[n.handle._id];if(n.binding.group===r&&a)throw new Error(`RenderGraph.compile: pass "${s.pass.name}" samples resource ${n.handle._id} through the view's global bind group, and pass "${a.pass.name}" attaches it. The global group stays bound while every pass draws, so a texture it holds cannot also be a render target. Sample it through a bind group the pass owns.`)}}}run(e){this.resolve(e),this.prepareCameras(e),this.execute(e)}resolve(e){this._activePasses.length=0,this._limitsChecked||this._assertAttachmentLimits(e);let t=++this._resolveTick,r=this._resolveCandidates;r.length=0;for(let m=0;m<this._passes.length;m++){let f=this._passes[m];(f.pass.condition?.(e)??!0)&&(f.candidateTick=t,r.push(f))}if(r.length===0)return;let o=this._resolveStack;o.length=0;for(let m=0;m<r.length;m++){let f=r[m];f.isAnchored&&(f.neededTick=t,o.push(f))}for(;o.length>0;){let m=o.pop().dependsOn;for(let f=0;f<m.length;f++){let p=m[f];p.candidateTick!==t||p.neededTick===t||(p.neededTick=t,o.push(p))}}for(let m=0;m<this._passes.length;m++){let f=this._passes[m];f.neededTick===t&&this._activePasses.push(f)}let s=this._activePasses.length;for(;this._acquireAt.length<s;)this._acquireAt.push([]),this._releaseAt.push([]);for(let m=0;m<s;m++)this._acquireAt[m].length=0,this._releaseAt[m].length=0,this._activePasses[m].copyCameras.length=0,this._activePasses[m].finishedColors.length=0,this._activePasses[m].depthResolves.length=0,this._activePasses[m].resolvesColor=!1;let i=this._resources.length;this._firstUseByResId.length<i&&(this._firstUseByResId=new Int32Array(i),this._lastUseByResId=new Int32Array(i),this._firstWriterByResId=new Int32Array(i),this._lastWriterByResId=new Int32Array(i),this._lastWrittenHandleByResId.length=i,this._depthResolvedAtByResId=new Int32Array(i));let n=this._firstUseByResId,a=this._lastUseByResId,c=this._firstWriterByResId,l=this._lastWriterByResId,u=this._lastWrittenHandleByResId,h=this._depthResolvedAtByResId;n.fill(-1,0,i),a.fill(-1,0,i),c.fill(-1,0,i),l.fill(-1,0,i),h.fill(-1,0,i);for(let m=0;m<s;m++){let f=this._activePasses[m].record.accesses;for(let p=0;p<f.length;p++){let g=f[p],_=g.handle._id,w=this._resources[_];if(w.kind==="transient"&&(n[_]===-1&&(n[_]=m),a[_]=m),g.mode==="write_attachment"||g.mode==="produce")c[_]===-1&&(c[_]=m),l[_]=m,w.type==="color"&&(u[_]=g.handle);else if(g.mode==="sample"&&g.handle._kind==="depth"&&w.kind==="transient"&&l[_]!==-1&&w.describe(e).antialias){let v=l[_],x=this._depthResolveByResId[_]._id;h[_]!==v&&(h[_]=v,this._activePasses[v].depthResolves.push(g.handle),n[x]===-1&&(n[x]=v)),a[x]=m}else g.mode==="sample"&&g.handle._kind==="color"&&w.kind==="transient"&&l[_]!==-1&&!this._activePasses[l[_]].resolvesColor&&w.describe(e).antialias&&(this._activePasses[l[_]].resolvesColor=!0)}}for(let m=0;m<i;m++){let f=n[m];f!==-1&&(this._acquireAt[f].push(m),this._releaseAt[a[m]].push(m));let p=l[m];p!==-1&&this._resources[m].type==="color"&&this._activePasses[p].finishedColors.push(u[m])}let d=this._camerasSeen;d.clear();for(let m=s-1;m>=0;m--){let f=this._activePasses[m],p=f.pass.camera;if(!p?.renderTexture||d.has(p))continue;let g=this._cameraTarget(p);l[g.color._id]===m&&(d.add(p),f.copyCameras.push(p),f.finishedColors.push(g.texture))}}prepareCameras(e){Ur(e.view3d.camera,e);for(let t=0;t<this._activePasses.length;t++){let r=this._activePasses[t].pass.camera;r&&(Es(r,e),Ur(r,e))}}execute(e){this._maybeResetRenderTargetCache(e),this._prepareDefaultTarget(e);let t=e.renderer,r=t.renderPipes.view3d,o=this._savedBind=t.renderTarget.getBindState(this._savedBind),s=o.target,i=!!o.flipY,n=this._bindOptions,a=t.renderTarget.isFrontFaceInverted(e.defaultTarget,i),c=a!==(t.type===De.WEBGL);e.defaultFrontFaceInverted=a;for(let l=0;l<this._activePasses.length;l++)this._activePasses[l].pass.prepare?.(e);for(let l=0;l<this._activePasses.length;l++){let u=this._activePasses[l],{pass:h}=u,d=this._acquireAt[l];for(let y=0;y<d.length;y++){let C=this._resources[d[y]],S=C.describe(e),D=Xt.getOptimalTexture(S);S.label&&(D.source.label=S.label),C.texture=D}let{target:m,flipY:f,frame:p}=this._resolveTarget(u,l,e,c,i);if(m===e.defaultTarget)e.activeTarget!==m&&(n.target=s,n.clear=Ne.NONE,n.frame=st(e.view3d.camera).frame,n.flipY=i,t.renderTarget.bind(n),e.activeTarget=m,e.activeViewport=e.viewport);else if(m!==null&&m!==e.activeTarget){let y=this._resolveClear(u,l);if(n.target=m,n.clear=y,n.frame=p??void 0,n.flipY=f,t.renderTarget.bind(n),(y&Ne.DEPTH)!==0&&u.depthHandle!==null&&u.depthHandle._id===this.sceneDepth._id&&(e.needsDepthClear=!1),e.activeTarget=m,p){let C=(m.colorTexture?.source??m.depthStencilTexture.source).resolution;e.activeViewport=oo(p,C,Ll)}}let g=u.sampleAccesses,_=u.lastSampleSourceUids;for(let y=0;y<g.length;y++){let C=g[y],S=C.binding,D=C.handle;D._kind==="depth"&&this._depthResolvedAtByResId[D._id]!==-1&&(D=this._depthResolveByResId[D._id]);let M=this._bindResource(D,e);S.group.setResource(M,S.slot),S.styleSlot!==void 0&&S.group.setResource(M.style,S.styleSlot);let B=M,A=B?.source?.uid??B?.uid??-1;if(A!==_[y]&&(_[y]=A,t.type===De.WEBGPU&&h.bit!==void 0)){let O=e.view3d._meshBatches;for(let L=0;L<O.length;L++){let U=O[L].drawLists[h.bit];U&&U.gpuData.bundleDirtyId++}}}let w=m!==null&&h.camera&&h.camera!==e.view3d.camera?h.camera:null,v=w&&Ls(w,e,e.activeViewport,this.resolution);if(w===null)h.render(e);else if(v){let y=e.activeViewport;r.setViewport(v),e.activeViewport=v,h.render(e),e.activeViewport=y,r.setViewport(y)}let x=u.depthResolves;for(let y=0;y<x.length;y++)this._resolveDepth(u,x[y],m,r,e);let b=x.length>0;!b&&u.resolvesColor&&(r.resolveColor(),b=!0);let T=u.copyCameras;for(let y=0;y<T.length;y++){let C=T[y],S=C.renderTexture,D=this._drawTarget(C,e),M=S.source.format;this._cameraTargetFormat(C)===M?r.copyColor(D,S,e):(!b&&D.target.colorTexture.source.antialias&&(r.resolveColor(),b=!0),r.outputColor(D,S,e,Mt(M)?null:e.view3d.toneMapping))}let P=u.finishedColors;for(let y=0;y<P.length;y++){let C=P[y],S=this.getTexture(C,e).source;!b&&S.antialias&&this._resources[C._id].kind==="transient"&&!this._cameraTargetColors.has(C._id)&&(r.resolveColor(),b=!0),S.autoGenerateMipmaps&&r.generateMips(C,e)}let I=this._releaseAt[l];for(let y=0;y<I.length;y++){let C=this._resources[I[y]];Xt.returnTexture(C.texture),C.texture=null}}t.renderTarget.bind(o),e.activeTarget=null,n.target=null,n.frame=void 0}unload(){if(!this._destroyed)for(let e=0;e<this._passes.length;e++)this._passes[e].pass.unload?.()}destroy(){if(!this._destroyed){this._destroyed=!0,this._releaseTransients();for(let e=0;e<this._passes.length;e++)this._passes[e].pass.destroy?.();this._renderTargetCache.destroy();for(let e=0;e<this._resources.length;e++){let t=this._resources[e];t.cachedTexture&&(t.cachedTexture.destroy(!1),t.cachedTexture=null),t.cachedDepthView&&(t.cachedDepthView.destroy(),t.cachedDepthView=null,t.cachedDepthViewSource=null)}this._resources=null,this._passes=null,this._activePasses=null,this._cameraTargets=null,this._cameraTargetColors=null,this._sceneDrawTarget=null}}_bindResource(e,t){let r=this.getTexture(e,t).source;if(e._kind!=="depth")return r;let o=this._resources[e._id];return o.cachedDepthViewSource!==r&&(o.cachedDepthView?.destroy(),o.cachedDepthView=new zt(r,{aspect:"depth-only"}),o.cachedDepthViewSource=r),o.cachedDepthView}getTexture(e,t){let r=this._resources[e._id];if(r.kind==="transient"){if(r.texture===null)throw new Error(`RenderGraph.getTexture: '${r.describe(t).label}' isn't alive here. A graph texture only exists inside the render of a pass that declared it, with b.read, b.sample or a write, so resolve it there and use it before render returns.`);return r.texture}let o=r.getter(t);if(o instanceof Z)return o;let s=o.source;return(!r.cachedTexture||r.cachedTexture.source!==s)&&(r.cachedTexture?.destroy(!1),r.cachedTexture=new Z({source:s})),r.cachedTexture}_assertAttachmentLimits(e){let t=e.renderer;for(let r=0;r<this._passes.length;r++){let o=this._passes[r];if(o.colorHandles.length<2)continue;let s=[];for(let i=0;i<o.colorHandles.length;i++){let n=this._resources[o.colorHandles[i]._id];s.push(n.kind==="transient"?n.describe(e):n.getter(e).source)}On(o.pass.name,s,t)}this._limitsChecked=!0}_attachmentSource(e,t){if(e.kind==="imported")return e.getter(t).source;if(e.texture===null)throw new Error("RenderGraph._resolveTarget: a transient attachment has not been allocated");return e.texture.source}_liveSource(e,t){return e.kind==="transient"&&e.texture===null?null:this._attachmentSource(e,t)}_importResource(e,t){let r=this._resources.length;return this._resources.push({kind:"imported",type:e,getter:t,cachedTexture:null,cachedDepthView:null,cachedDepthViewSource:null}),{_kind:e,_id:r}}_ensureDepthResolve(e){let t=e._id;if(this._depthResolveByResId[t])return;let r=this._resources[t],o={width:0,height:0,format:Sr,scaleMode:"nearest"};this._depthResolveByResId[t]=this._createTransient("depth",s=>{let i=r.describe(s);return o.width=i.width,o.height=i.height,o.format=i.format,o.label??=`${i.label??"depthTransient"}Resolve`,o})}_resolveDepth(e,t,r,o,s){if(r===null||e.depthHandle===null||e.depthHandle._id!==t._id)throw new Error(`RenderGraph: pass "${e.pass.name}" is the last writer of a multisampled depth before a pass samples it, but doesn't attach it; a multisampled depth is resolved from the target that drew it.`);let{frame:i,source:n}=this.getTexture(t,s),a=this.getTexture(this._depthResolveByResId[t._id],s);Dr.target=r,oo(i,n.resolution,Dr.viewport),o.copyDepth(Dr,a,s),Dr.target=null}_createTransient(e,t){let r=this._resources.length;return this._resources.push({kind:"transient",type:e,describe:t,texture:null,cachedTexture:null,cachedDepthView:null,cachedDepthViewSource:null}),{_kind:e,_id:r}}_resolveTarget(e,t,r,o,s){let i=El,n=e.attachments;if(n===null)return i.target=null,i.flipY=s,i.frame=null,i;let a=e.colorHandles,c=!1,l=null,u=s;if(n.colors)for(let h=0;h<a.length;h++){let d=a[h]._id,m=this._resources[d],f=this._attachmentSource(m,r);l===null&&m.kind==="transient"&&(l=m.texture.frame,u=this._cameraTargetColors.has(d)?s:o),n.colors[h].texture!==f&&(n.colors[h].texture=f,c=!0)}if(e.depthHandle!==null){let h=this._resources[e.depthHandle._id],d=this._attachmentSource(h,r);l===null&&h.kind==="transient"&&(l=h.texture.frame,u=o),n.depth.texture!==d&&(n.depth.texture=d,c=!0)}return i.flipY=u,(c||e.cachedTarget===null)&&(e.cachedTarget=this._renderTargetCache.get(n)),i.target=e.cachedTarget,n.colors&&i.target!==r.defaultTarget&&this._setColorAttachments(i.target,e,t),i.frame=l,i}_inputClamp(e,t,r){if(this._resources[e._id].kind!=="transient")throw new Error(`RenderGraph._inputClamp: resource ${e._id} is imported, not a transient`);let{frame:o,source:s}=this.getTexture(e,t),i=.5/s.pixelWidth,n=.5/s.pixelHeight;r[0]=i,r[1]=n,r[2]=o.width/s.pixelWidth-i,r[3]=o.height/s.pixelHeight-n}_invalidatePerPassTargets(){for(let e=0;e<this._passes.length;e++)this._passes[e].cachedTarget=null;for(let e of this._cameraTargets.values())e.draw=null;this._sceneDrawTarget=null}_prepareDefaultTarget(e){e.defaultTarget.ensureDepthStencilTexture();let t=e.defaultTarget.colorTexture.source,r=e.defaultTarget.depthStencilTexture.source,o=this._defaultCacheKey;o.colors[0].texture===t&&o.depth.texture===r||(o.colors[0].texture=t,o.depth.texture=r,this._renderTargetCache.addToCache(o,e.defaultTarget),this._renderTargetCache.addToCache(this._defaultCacheKeyReadOnlyDepth,e.defaultTarget))}_setColorAttachments(e,t,r){let o=e.colorAttachments,s=o.length>1;for(let i=0;i<o.length;i++){let n=o[i],a=t.colorHandles[i]._id,c=this._clearValueById[a];if(n.clearValue!==c&&(n.clearValue=c),s){let l=this._effectiveLoadOp(a,r);n.loadOp!==l&&(n.loadOp=l)}}}_resolveClear(e,t){let r=e.record.accesses,o=!1,s=!1;for(let i=0;i<r.length;i++){let n=r[i];n.mode==="write_attachment"&&this._effectiveLoadOp(n.handle._id,t)==="clear"&&(n.handle._kind==="color"?o=!0:n.handle._kind==="depth"&&(s=!0))}return o&&s?Ne.ALL:o?Ne.COLOR:s?Ne.DEPTH:Ne.NONE}_effectiveLoadOp(e,t){return this._firstWriterByResId[e]!==t?"load":this._resources[e].kind==="transient"||e===this.defaultDepth._id?"clear":"load"}_maybeResetRenderTargetCache(e){let t=e.defaultTarget.colorTexture.source,r=e.defaultTarget.depthStencilTexture?.source,o=t.uid,s=r?r.uid:-1,i=this._lastColorUid!==-1&&o!==this._lastColorUid,n=this._lastDepthUid!==-1&&s!==this._lastDepthUid,a=this._lastWidth!==-1&&(t.pixelWidth!==this._lastWidth||t.pixelHeight!==this._lastHeight);(i||n||a)&&(this._renderTargetCache.reset(),this._invalidatePerPassTargets(),this._defaultCacheKey.colors[0].texture=Z.EMPTY.source,this._defaultCacheKey.depth.texture=Z.EMPTY.source),this._lastColorUid=o,this._lastDepthUid=s,this._lastWidth=t.pixelWidth,this._lastHeight=t.pixelHeight}_releaseTransients(){for(let e=0;e<this._passes.length;e++){let t=this._passes[e].sampleAccesses;for(let r=0;r<t.length;r++){let o=t[r];if(this._resources[o.handle._id].kind!=="transient")continue;let s=o.binding,i=o.handle._kind==="depth"?rr:Z.EMPTY.source;s.group.setResource(i,s.slot),s.styleSlot!==void 0&&s.group.setResource(Z.EMPTY.source.style,s.styleSlot)}}}};var Nn={name:"background",attributes:{aPosition:"float32x3"},interStage:{vDir:"vec3<f32>"},bindings:{background:{uCube:"texture_cube<f32>",uCubeSampler:"sampler"}}},so={name:"backgroundGradient",attributes:{aPosition:"float32x3"},interStage:{vDir:"vec3<f32>"},bindings:{background:{uSkyColor:"vec3<f32>",uGroundColor:"vec3<f32>",uUp:"vec3<f32>"}}},zn=`#version 300 es

{{header}}

void main() {
  vDir = aPosition;

  mat4 view = uViewMatrix;
  view[3].xyz = vec3(0.0);

  vec4 clip = uProjectionMatrix * view * vec4(aPosition, 1.0);
  gl_Position = clip.xyww;
}
`,Hn={vertex:zn,fragment:`#version 300 es

{{header}}

out vec4 fragColor;

void main() {
  vec4 sampleColor = texture(uCube, normalize(vDir));
  vec3 sampleLinear = decodeToLinear(sampleColor.rgb);
  vec3 finalColor = sampleLinear * uExposure;
  {{end}}
  fragColor = vec4(finalColor, sampleColor.a);
}
`},qn={vertex:zn,fragment:`#version 300 es

{{header}}

out vec4 fragColor;

void main() {
  float t = dot(normalize(vDir), uUp) * 0.5 + 0.5;
  vec3 finalColor = mix(uGroundColor, uSkyColor, t) * uExposure;
  {{end}}
  fragColor = vec4(finalColor, 1.0);
}
`};function Kn(){let t=[],r=o=>{let s=[0,1,2,0,2,3];for(let i=0;i<s.length;i++){let n=o[s[i]];t.push(n[0],n[1],n[2])}};return r([[1,-1,-1],[1,-1,1],[1,1,1],[1,1,-1]]),r([[-1,-1,1],[-1,-1,-1],[-1,1,-1],[-1,1,1]]),r([[-1,1,-1],[1,1,-1],[1,1,1],[-1,1,1]]),r([[-1,-1,1],[1,-1,1],[1,-1,-1],[-1,-1,-1]]),r([[-1,-1,1],[-1,1,1],[1,1,1],[1,-1,1]]),r([[1,-1,-1],[1,1,-1],[-1,1,-1],[-1,-1,-1]]),new ht({attributes:{aPosition:t}})}function Wn(){let e=new dt;return e.depthTest=!1,e.depthMask=!1,e.culling=!1,e.blend=!1,e}var $n=`
@vertex
fn mainVertex(input: VertexInput) -> VertexOutput {
  var output: VertexOutput;

  output.vDir = input.aPosition;

  var view = camera.uViewMatrix;
  view[3] = vec4<f32>(0.0, 0.0, 0.0, view[3].w);

  let clip = camera.uProjectionMatrix * view * vec4<f32>(input.aPosition, 1.0);
  output.position = vec4<f32>(clip.x, clip.y, clip.w, clip.w);

  return output;
}
`,kl={bindGroups:[{name:"global",ubo:!0},"camera","background"],gpu:`
{{header}}
${$n}
@fragment
fn mainFragment(input: FragmentInput) -> @location(0) vec4<f32> {
  let sample = textureSample(uCube, uCubeSampler, normalize(input.vDir));
  let sampleLinear = decodeToLinear(sample.rgb);
  var finalColor = sampleLinear * global.uExposure;
  {{fragmentEnd}}
  return vec4<f32>(finalColor, sample.a);
}
`,gl:Hn},Ol={bindGroups:[{name:"global",ubo:!0},"camera","background"],gpu:`
{{header}}
${$n}
@fragment
fn mainFragment(input: FragmentInput) -> @location(0) vec4<f32> {
  let t = dot(normalize(input.vDir), background.uUp) * 0.5 + 0.5;
  var finalColor = mix(background.uGroundColor, background.uSkyColor, t) * global.uExposure;
  {{fragmentEnd}}
  return vec4<f32>(finalColor, 1.0);
}
`,gl:qn},jn=class extends he{_geometry;_state;_cubeBindGroup;_skyColor=new Float32Array(3);_groundColor=new Float32Array(3);_up=new Float32Array(3);_gradientUniforms;_gradientBindGroup;_shader=null;_cachedToneBit=null;_cachedBackgroundBit=null;_cachedDecodeBit=null;_destroyed=!1;constructor(e){super({renderer:e.renderer,name:"background",description:"Draws the View3D cubemap, hemisphere or colour background behind scene geometry.",bit:G.BACKGROUND,camera:e.camera,attachedOutputs:e.attachedOutputs}),this._geometry=Kn(),this._state=Wn(),this._cubeBindGroup=new ut({uCube:Bt.source,uCubeSampler:Bt.source.style}),this._gradientUniforms=new ge({uSkyColor:{value:this._skyColor,type:"vec3<f32>"},uGroundColor:{value:this._groundColor,type:"vec3<f32>"},uUp:{value:this._up,type:"vec3<f32>"}}),this._gradientBindGroup=new ut({background:this._gradientUniforms})}setup(e){this._writeTarget(e)}condition(e){return e.view3d.background!==null}render(e){let{view3d:t}=e,r=t.background;if(r===null)return;let o,s,i,n=null;r instanceof _e?(o=Nn,n=vs(!Mt(r.source.format)),s=kl,this._cubeBindGroup.setResource(r.source,"uCube"),this._cubeBindGroup.setResource(r.source.style,"uCubeSampler"),i=this._cubeBindGroup):(o=so,s=Ol,typeof r=="number"?(We(this._skyColor,0,oe.shared.setValue(r)),this._groundColor.set(this._skyColor),this._up.fill(0)):ks(r,this._skyColor,this._groundColor,this._up),i=this._gradientBindGroup);let a=t._toneMappingBit;if(this._shader&&(this._cachedToneBit!==a||this._cachedBackgroundBit!==o||this._cachedDecodeBit!==n)&&(this._shader.destroy(),this._shader=null),!this._shader){let c=[o];n&&c.push(n),a&&c.push(a),this._shader=this.pipe.renderer.material3d.compilePassShader(c,s),this._cachedToneBit=a,this._cachedBackgroundBit=o,this._cachedDecodeBit=n,o===so&&(this._cubeBindGroup.setResource(Bt.source,"uCube"),this._cubeBindGroup.setResource(Bt.source.style,"uCubeSampler"))}this._shader.groups[0]=e.globalBindGroup,this._shader.groups[1]=st(this.camera??t.camera).bindGroup,this._shader.groups[2]=i,this.pipe.renderGeometry(this._geometry,this._shader,this._state)}unload(){this._gradientUniforms.buffer?.unload()}destroy(){this._destroyed||(this._destroyed=!0,this._shader?.destroy(),this._shader=null,this._geometry.destroy(!0),this._cubeBindGroup.destroy(),this._gradientBindGroup.destroy(),this._gradientUniforms.buffer?.destroy())}};var we=class extends he{_forward;cullResults=new Os;constructor(e){super(e),this._forward={bit:this.bit,bindsMaterial:!this.descriptor?.shaderDescriptor&&(this.bit&G.MATERIAL_PASS_MASK)!==0,cullResults:this.cullResults,camera:this.camera,sort:e.sort,cache:e.cache},this._updatesViewKey=e.sort==="key"}setup(e){this._writeTarget(e)}condition(e){let t=e.view3d._meshBatches;for(let r=0;r<t.length;r++){let o=t[r].drawLists[this.bit];if(o&&o.view.count>0)return!0}return!1}prepare(e){this.pipe.prepareForward(this._forward,e)}render(e){this.pipe.renderForward(this._forward,e)}unload(){this.cullResults.unload()}destroy(){this.cullResults.release(),super.destroy()}};var Yn=class extends we{opaqueColorHandle;opaqueDepthHandle;constructor(e){super({renderer:e.renderer,name:"blendedRefraction",description:"Draws distance-sorted refractive materials using opaque color and depth copies.",bit:G.BLENDED_REFRACTION,sort:"distance",camera:e.camera}),this.opaqueColorHandle=e.opaqueColorHandle,this.opaqueDepthHandle=e.opaqueDepthHandle}setup(e){e.writeColor(e.targetColor),e.readDepthAttachment(e.targetDepth),e.sample(this.opaqueColorHandle,e.globalTextureBindings.opaqueColor),e.sample(this.opaqueDepthHandle,e.globalTextureBindings.opaqueDepth)}};var Xn=class extends he{opaqueDepthHandle;constructor(e){super({renderer:e.renderer,name:"copyDepth",description:"Copies opaque depth into a texture for later screen-space sampling.",bit:G.NONE,camera:e.camera}),this.opaqueDepthHandle=e.opaqueDepthHandle}setup(e){e.read(e.targetDepth),e.produce(this.opaqueDepthHandle)}render(e){let t=e.view3d._graph;this.pipe.copyDepth(t._drawTarget(this.camera,e),t.getTexture(this.opaqueDepthHandle,e),e)}};var Qn=class extends he{opaqueColorHandle;_backBufferWarned=!1;constructor(e){super({renderer:e.renderer,name:"copyOpaque",description:"Copies opaque color for transmission and refraction passes to sample.",bit:G.NONE,camera:e.camera}),this.opaqueColorHandle=e.opaqueColorHandle}setup(e){e.read(e.targetColor),e.produce(this.opaqueColorHandle)}render(e){if(!this.camera&&!this._backBufferWarned){this._backBufferWarned=!0;let r=this.pipe.renderer;r.type===De.WEBGL&&!r.backBuffer.useBackBuffer&&Pe(`pixijs-3d-copy-opaque-backbuffer-${r.uid}`,"[@pixi/3d] Glass is drawing with useBackBuffer off, so a View3D drawn straight to an opaque canvas refracts nothing. Pass useBackBuffer: true when you create the Application or renderer.")}let t=e.view3d._graph;this.pipe.copyColor(t._drawTarget(this.camera,e),t.getTexture(this.opaqueColorHandle,e),e)}};var Zn=class extends he{constructor(e){super({renderer:e.renderer,name:"depthClear",description:"Clears this View3D depth region before scene geometry renders.",bit:G.NONE,camera:e.camera,attachedOutputs:e.attachedOutputs})}setup(e){this._writeTarget(e)}render(e){if(!this.camera){if(!e.needsDepthClear)return;e.needsDepthClear=!1}this.pipe.clearDepth(e)}};var Jn=class extends we{constructor(e){super({renderer:e.renderer,name:"opaque",description:"Draws opaque scene geometry into scene color and depth.",bit:G.OPAQUE,sort:"key",camera:e.camera,attachedOutputs:e.attachedOutputs})}};var ea=class extends we{opaqueColorHandle;constructor(e){super({renderer:e.renderer,name:"transmission",description:"Draws transmissive materials using the opaque scene color behind them.",bit:G.TRANSMISSION,sort:"key",camera:e.camera,attachedOutputs:e.attachedOutputs}),this.opaqueColorHandle=e.opaqueColorHandle}setup(e){super.setup(e),e.sample(this.opaqueColorHandle,e.globalTextureBindings.opaqueColor)}};var ta=class extends we{constructor(e){super({renderer:e.renderer,name:"transparent",description:"Draws distance-sorted transparent scene geometry after opaque and refractive content.",bit:G.TRANSPARENT,sort:"distance",camera:e.camera,attachedOutputs:e.attachedOutputs})}};var ra={name:"envSourceCube",gpu:{header:`
fn sampleEnvironment(dir: vec3<f32>, roughness: f32) -> vec3<f32> {
  let maxMip = f32(textureNumLevels(uEnvironmentTexture) - 1u);
  return textureSampleLevel(uEnvironmentTexture, uSampler, dir, roughness * maxMip).rgb;
}
`},gl:{header:`
vec3 sampleEnvironment(vec3 dir, float roughness) {
  return textureLod(uEnvironmentTexture, dir, roughness * uEnvironmentMaxMipLevel).rgb;
}
`}};var io={name:"envSourceDefault",gpu:{header:`
fn sampleEnvironment(dir: vec3<f32>, roughness: f32) -> vec3<f32> {
  return vec3<f32>(0.0);
}
`},gl:{header:`
vec3 sampleEnvironment(vec3 dir, float roughness) {
  return vec3(0.0);
}
`}};var oa={name:"envSourceHemisphere",gpu:{header:`
fn sampleEnvironment(dir: vec3<f32>, roughness: f32) -> vec3<f32> {
  let t = dot(dir, global.uHemisphereUp) * 0.5 + 0.5;
  return mix(global.uHemisphereGround, global.uHemisphereSky, t);
}
`},gl:{header:`
vec3 sampleEnvironment(vec3 dir, float roughness) {
  float t = dot(dir, uHemisphereUp) * 0.5 + 0.5;
  return mix(uHemisphereGround, uHemisphereSky, t);
}
`}};var sa={name:"exp2Fog",interStage:{vFogDepth:"f32"},gpu:{vertex:{afterTransform:`
  output.vFogDepth = -(camera.uViewMatrix * worldPosition).z;
`},fragment:{end:`
  let fogD = global.uFogParams.z * input.vFogDepth;
  let fogFactor = 1.0 - exp(-fogD * fogD);
  finalColor = mix(finalColor, global.uFogColor, fogFactor);
`}},gl:{vertex:{afterTransform:`
  vFogDepth = -(uViewMatrix * worldPosition).z;
`},fragment:{end:`
  float fogD = uFogParams.z * vFogDepth;
  float fogFactor = 1.0 - exp(-fogD * fogD);
  finalColor = mix(finalColor, uFogColor, fogFactor);
`}}};var ia={name:"exponentialFog",interStage:{vFogDepth:"f32"},gpu:{vertex:{afterTransform:`
  output.vFogDepth = -(camera.uViewMatrix * worldPosition).z;
`},fragment:{end:`
  let fogFactor = 1.0 - exp(-global.uFogParams.z * input.vFogDepth);
  finalColor = mix(finalColor, global.uFogColor, fogFactor);
`}},gl:{vertex:{afterTransform:`
  vFogDepth = -(uViewMatrix * worldPosition).z;
`},fragment:{end:`
  float fogFactor = 1.0 - exp(-uFogParams.z * vFogDepth);
  finalColor = mix(finalColor, uFogColor, fogFactor);
`}}};var na={name:"linearFog",interStage:{vFogDepth:"f32"},gpu:{vertex:{afterTransform:`
  output.vFogDepth = -(camera.uViewMatrix * worldPosition).z;
`},fragment:{end:`
  let fogFactor = smoothstep(global.uFogParams.x, global.uFogParams.y, input.vFogDepth);
  finalColor = mix(finalColor, global.uFogColor, fogFactor);
`}},gl:{vertex:{afterTransform:`
  vFogDepth = -(uViewMatrix * worldPosition).z;
`},fragment:{end:`
  float fogFactor = smoothstep(uFogParams.x, uFogParams.y, vFogDepth);
  finalColor = mix(finalColor, uFogColor, fogFactor);
`}}};var aa=24;function Vl(e,t,r){t.set(e.cameraData.viewProjection.elements,r),t[r+16]=e.bias,t[r+17]=e.normalBias,t[r+18]=e.mapSize,t[r+19]=e.cascadeCount;let o=e.splits;t[r+20]=o?.[0]??1e30,t[r+21]=o?.[1]??1e30,t[r+22]=o?.[2]??1e30,t[r+23]=o?.[3]??1e30}var ca=class{data=new Float32Array(As*aa);_count=0;get count(){return this._count}reset(){this._count=0}add(e){Vl(e,this.data,this._count*aa),this._count++}};var Ul=new Set(["r8unorm","rg8unorm","rgba8unorm","rgba8unorm-srgb","bgra8unorm","rgb10a2unorm","r16float","rg16float","rgba16float","rg11b10ufloat"]);function la(e,t){return t==="rgba8unorm"&&e.type===De.WEBGL?!1:Ul.has(t)}var nt=class ha{origin;direction;type="ray";constructor(t,r){this.origin=t!==void 0?t:new H,this.direction=r!==void 0?r:new H(0,0,-1)}set(t,r){return this.origin.copyFrom(t),this.direction.copyFrom(r),this}copyFrom(t){return this.origin.copyFrom(t.origin),this.direction.copyFrom(t.direction),this}copyTo(t){return t.origin.copyFrom(this.origin),t.direction.copyFrom(this.direction),t}clone(){return new ha().copyFrom(this)}equals(t){return t.origin.equals(this.origin)&&t.direction.equals(this.direction)}at(t,r){return r||=new H,r.x=this.origin.x+this.direction.x*t,r.y=this.origin.y+this.direction.y*t,r.z=this.origin.z+this.direction.z*t,r}closestPointToPoint(t,r){r||=new H;let o=t.x-this.origin.x,s=t.y-this.origin.y,i=t.z-this.origin.z,n=o*this.direction.x+s*this.direction.y+i*this.direction.z;return n<0?r.copyFrom(this.origin):r.copyFrom(this.origin).addScaledVector(this.direction,n)}distanceToPoint(t){return Math.sqrt(this.distanceSqToPoint(t))}distanceSqToPoint(t){let r=t.x-this.origin.x,o=t.y-this.origin.y,s=t.z-this.origin.z,i=r*this.direction.x+o*this.direction.y+s*this.direction.z;if(i<0)return this.origin.distanceToSquared(t);let n=this.origin.x+this.direction.x*i,a=this.origin.y+this.direction.y*i,c=this.origin.z+this.direction.z*i,l=n-t.x,u=a-t.y,h=c-t.z;return l*l+u*u+h*h}intersectSphere(t,r){let o=this.intersectSphereT(t);return o===-1?null:this.at(o,r)}intersectSphereT(t){if(t.radius<0)return-1;let r=t.center.x-this.origin.x,o=t.center.y-this.origin.y,s=t.center.z-this.origin.z,i=r*this.direction.x+o*this.direction.y+s*this.direction.z,n=r*r+o*o+s*s-i*i,a=t.radius*t.radius;if(n>a)return-1;let c=Math.sqrt(a-n),l=i-c,u=i+c;return u<0?-1:l<0?u:l}intersectsSphere(t){return t.radius<0?!1:this.distanceSqToPoint(t.center)<=t.radius*t.radius}intersectPlane(t,r){let o=t.normal.dot(this.direction);if(o===0)return t.distanceToPoint(this.origin)===0?(r||=new H,r.copyFrom(this.origin)):null;let s=-t.distanceToPoint(this.origin)/o;return s<0?null:this.at(s,r)}intersectsPlane(t){let r=t.distanceToPoint(this.origin);return r===0?!0:t.normal.dot(this.direction)*r<0}intersectBox(t,r){let o=this.intersectBoxT(t);return o===-1?null:this.at(o,r)}intersectsBox(t){return this.intersectBoxT(t)!==-1}applyMatrix4(t,r=this){return r!==this&&r.copyFrom(this),r.origin.applyAffineMatrix4(t),r.direction.transformDirection(t),r}intersectBoxT(t){let r=1/this.direction.x,o=1/this.direction.y,s=1/this.direction.z,i=this.origin,n,a,c,l,u,h;return r>=0?(n=(t.min.x-i.x)*r,a=(t.max.x-i.x)*r):(n=(t.max.x-i.x)*r,a=(t.min.x-i.x)*r),o>=0?(c=(t.min.y-i.y)*o,l=(t.max.y-i.y)*o):(c=(t.max.y-i.y)*o,l=(t.min.y-i.y)*o),n>l||c>a||((c>n||Number.isNaN(n))&&(n=c),(l<a||Number.isNaN(a))&&(a=l),s>=0?(u=(t.min.z-i.z)*s,h=(t.max.z-i.z)*s):(u=(t.max.z-i.z)*s,h=(t.min.z-i.z)*s),n>h||u>a)||((u>n||Number.isNaN(n))&&(n=u),(h<a||Number.isNaN(a))&&(a=h),a<0)?-1:n>=0?n:a}toString(){return`[@pixi/3d/math:Ray origin=(${this.origin.x}, ${this.origin.y}, ${this.origin.z}) direction=(${this.direction.x}, ${this.direction.y}, ${this.direction.z})]`}};var gt=class ua{x=0;y=0;static get shared(){return no.x=0,no.y=0,no}constructor(t=0,r=0){this.x=t,this.y=r}set(t=0,r=t){return this.x=t,this.y=r,this}copyFrom(t){return this.x=t.x,this.y=t.y,this}copyTo(t){return t.set(this.x,this.y),t}equals(t){return t.x===this.x&&t.y===this.y}clone(){return new ua(this.x,this.y)}toString(){return`[@pixi/3d/math:Vector2 x=${this.x} y=${this.y}]`}fromArray(t,r=0){return this.x=t[r],this.y=t[r+1],this}toArray(t=[],r=0){return t[r]=this.x,t[r+1]=this.y,t}add(t,r=this){return r.x=this.x+t.x,r.y=this.y+t.y,r}subtract(t,r=this){return r.x=this.x-t.x,r.y=this.y-t.y,r}multiply(t,r=this){return r.x=this.x*t.x,r.y=this.y*t.y,r}multiplyScalar(t,r=this){return r.x=this.x*t,r.y=this.y*t,r}divide(t,r=this){return r.x=this.x/t.x,r.y=this.y/t.y,r}divideScalar(t,r=this){return this.multiplyScalar(1/t,r)}addScaledVector(t,r,o=this){return o.x=this.x+t.x*r,o.y=this.y+t.y*r,o}negate(t=this){return t.x=-this.x,t.y=-this.y,t}min(t,r=this){return r.x=Math.min(this.x,t.x),r.y=Math.min(this.y,t.y),r}max(t,r=this){return r.x=Math.max(this.x,t.x),r.y=Math.max(this.y,t.y),r}clamp(t,r,o=this){return o.x=Er(this.x,t.x,r.x),o.y=Er(this.y,t.y,r.y),o}normalize(t=this){let r=1/(Math.sqrt(this.x*this.x+this.y*this.y)||1);return t.x=this.x*r,t.y=this.y*r,t}setLength(t,r=this){let o=t/(Math.sqrt(this.x*this.x+this.y*this.y)||1);return r.x=this.x*o,r.y=this.y*o,r}magnitude(){return Math.sqrt(this.x*this.x+this.y*this.y)}magnitudeSquared(){return this.x*this.x+this.y*this.y}distanceTo(t){let r=this.x-t.x,o=this.y-t.y;return Math.sqrt(r*r+o*o)}distanceToSquared(t){let r=this.x-t.x,o=this.y-t.y;return r*r+o*o}dot(t){return this.x*t.x+this.y*t.y}angle(){return Math.atan2(this.y,this.x)}cross(t){return this.x*t.y-this.y*t.x}applyMatrix3(t,r=this){let o=this.x,s=this.y,i=t.elements;return r.x=i[0]*o+i[3]*s+i[6],r.y=i[1]*o+i[4]*s+i[7],r}rotate(t,r=this){let o=Math.cos(t),s=Math.sin(t),i=this.x,n=this.y;return r.x=i*o-n*s,r.y=i*s+n*o,r}rotateAround(t,r,o=this){let s=Math.cos(r),i=Math.sin(r),n=this.x-t.x,a=this.y-t.y;return o.x=n*s-a*i+t.x,o.y=n*i+a*s+t.y,o}},no=new gt;function da(){return{point:new H,normal:new H,uv:new gt,distance:-1,triangleIndex:-1}}function _t(){return{target:null,point:new H,localPoint:new H,normal:new H,uv:new gt,distance:-1,triangleIndex:-1}}function ma(e,t){t.target=e.target,t.point.copyFrom(e.point),t.localPoint.copyFrom(e.localPoint),t.normal.copyFrom(e.normal),t.uv.copyFrom(e.uv),t.distance=e.distance,t.triangleIndex=e.triangleIndex}function fa(e,t,r,o=1/0){if(t.topology!=="triangle-list")return-1;let s=t.bounds3D,i=e.intersectBoxT(s);if(i===-1||i>=o&&!s.containsPoint(e.origin))return-1;let n=t.attributes.aPosition;if(!n)return-1;let a=n.buffer.data;if(!(a instanceof Float32Array))return-1;let c=t.indexBuffer,l=c?c.data:null,u=l?l.length/3:a.length/9,h=e.origin.x,d=e.origin.y,m=e.origin.z,f=e.direction.x,p=e.direction.y,g=e.direction.z,_=o,w=-1,v=0,x=0,b=0,T=0,P=0;for(let C=0;C<u;C++){let S=l?l[C*3]:C*3,D=l?l[C*3+1]:C*3+1,M=l?l[C*3+2]:C*3+2,B=a[S*3],A=a[S*3+1],O=a[S*3+2],L=a[D*3],U=a[D*3+1],X=a[D*3+2],F=a[M*3],K=a[M*3+1],E=a[M*3+2],R=L-B,V=U-A,N=X-O,z=F-B,Q=K-A,q=E-O,J=p*q-g*Q,ee=g*z-f*q,ce=f*Q-p*z,me=R*J+V*ee+N*ce;if(me>-1e-7&&me<1e-7)continue;let be=1/me,tt=h-B,Ve=d-A,Ue=m-O,Ge=be*(tt*J+Ve*ee+Ue*ce);if(Ge<0||Ge>1)continue;let rt=Ve*N-Ue*V,Ao=Ue*R-tt*N,Fo=tt*V-Ve*R,Ar=be*(f*rt+p*Ao+g*Fo);if(Ar<0||Ge+Ar>1)continue;let Fr=be*(z*rt+Q*Ao+q*Fo);Fr<1e-7||Fr>=_||(_=Fr,w=C,v=Ge,x=Ar,b=V*q-N*Q,T=N*z-R*q,P=R*Q-V*z)}if(w<0)return-1;let I=Math.sqrt(b*b+T*T+P*P);I>0?r.normal.set(b/I,T/I,P/I):r.normal.set(0,0,0),r.point.set(h+f*_,d+p*_,m+g*_),r.distance=_,r.triangleIndex=w;let y=t.attributes.aUV?.buffer.data;if(y instanceof Float32Array&&l){let C=l[w*3],S=l[w*3+1],D=l[w*3+2],M=1-v-x;r.uv.x=y[C*2]*M+y[S*2]*v+y[D*2]*x,r.uv.y=y[C*2+1]*M+y[S*2+1]*v+y[D*2+1]*x}else if(y instanceof Float32Array){let C=w*3,S=w*3+1,D=w*3+2,M=1-v-x;r.uv.x=y[C*2]*M+y[S*2]*v+y[D*2]*x,r.uv.y=y[C*2+1]*M+y[S*2+1]*v+y[D*2+1]*x}else r.uv.x=v,r.uv.y=x;return _}function pa(e){if(e instanceof re){let t=e.center,r=Math.sqrt(t.x*t.x+t.y*t.y+t.z*t.z)+Math.max(e.radius,0);return r*r}if(e instanceof te||e instanceof k){let{min:t,max:r}=e instanceof k?e.bounds3D:e,o=Math.max(t.x*t.x,r.x*r.x),s=Math.max(t.y*t.y,r.y*r.y),i=Math.max(t.z*t.z,r.z*r.z);return o+s+i}return e.boundingRadiusSq}function ga(e,t,r,o=1/0){if(t instanceof te){let s=e.intersectBoxT(t);return s===-1?-1:(e.at(s,r.point),r.distance=s,r.normal.set(0,0,0),r.uv.x=0,r.uv.y=0,r.triangleIndex=-1,s)}if(t instanceof re){let s=e.intersectSphereT(t);return s===-1?-1:(e.at(s,r.point),r.distance=s,r.normal.set(0,0,0),r.uv.x=0,r.uv.y=0,r.triangleIndex=-1,s)}return t instanceof k?fa(e,t,r,o):t.raycast(e,r)}var at={};function Fe(e){let t=e,r=t._pick3D;return r===void 0&&(r=t._pick3D={token:at,hit:_t(),hasHit:!1,target:null,currentTarget:null},Object.defineProperties(t,_a)),r}var _a={hit3D:{configurable:!0,get(){let e=Fe(this);return e.token===this.nativeEvent&&e.hasHit?e.hit:null}},target3D:{configurable:!0,get(){let e=Fe(this);return e.token===this.nativeEvent?e.target:null}},currentTarget3D:{configurable:!0,get(){let e=Fe(this);return e.token===this.nativeEvent?e.currentTarget:null}}};Object.defineProperties(Xo.prototype,_a);var ba=["pointerdown","pointerup","pointermove","pointerupoutside","pointerout","pointerover","pointertap","click","tap","rightclick","contextmenu","mousedown","mouseup","mousemove","mouseupoutside","rightdown","rightup","rightupoutside","touchstart","touchmove","touchend","touchendoutside"],xa=200,Gl=6e4,va=Object.create(null);for(let e of[...ba,"mouseover","mouseout","wheel"])e.endsWith("outside")||(va[e]={onKey:"on"+e,captureKey:e+"capture"});function de(e,t,r){let o=e,s=e._events[t];if(s)if("fn"in s)s.once&&o.removeListener(t,s.fn,void 0,!0),s.fn.call(s.context,r);else for(let i=0,n=s.length;i<n&&!r.propagationImmediatelyStopped;i++)s[i].once&&o.removeListener(t,s[i].fn,void 0,!0),s[i].fn.call(s[i].context,r)}var Nl=0,zl=1,ya=2,ao=3;function Te(e,t){return e[t]}var lo=!1;Yt.register({clear:()=>{lo=!1}});function co(e){if(e.length===0)return null;let t=e[0];for(let r=1;r<e.length&&e[r].parent===t;r++)t=e[r];return t}var wa=class{_view;_interactiveList=[];enableGlobalMoveEvents=!0;_dynamicPickCount=0;_clipVolumeCount=0;_currentPick3D=null;_hitAreaShape=null;_hitAreaProxy={contains:(e,t)=>{let r=this._hitAreaShape;return r!==null&&!r.contains(e,t)?(this._currentPick3D=null,!1):this._containsPoint(e,t)}};_pointerRecords=new Map;_recordPool=[];_pathPool=[];_clickHistories=new Map;_clickHistoryPool=[];_movePickToken=at;_movePick3D=null;_cursorFallback;_lastHit=_t();_raycastHit=_t();_scratchWorldRay=new nt;_scratchGlobal=new gt;_scratchLocalRay=new nt;_scratchNormalMatrix=new Y;_scratchWorldPoint=new H;_scratchCenter=new H;_scratchHit=da();_scratchClipRay=new nt;_scratchClipPoint=new H;constructor(e){this._view=e,e.eventMode="static";for(let t of ba)e.on(t,r=>this._dispatch3DEvent(t,r));e.on("wheel",t=>this._forwardToPick(t,"wheel",this._currentPick3D)),e.on("globalpointermove",t=>this._dispatchGlobalMove(t))}destroy(){for(let[t,r]of this._pointerRecords)this._freePointerRecord(t,r);this._clickHistories=null,this._clickHistoryPool=null,this._recordPool=null,this._pathPool=null;let e=this._interactiveList;for(let t=0;t<e.length;t++)e[t]._pickIndex=-1;e.length=0,this._currentPick3D=null,this._hitAreaShape=null,this._movePick3D=null,this._movePickToken=at,this._clipVolumeCount=0}get _cursor(){return this._currentPick3D?.cursor??this._cursorFallback}set _cursor(e){this._cursorFallback=e}_containsPoint(e,t){if(!lo&&Qt.defaultEventMode!==void 0&&(lo=!0,Qt.defaultEventMode!=="passive"&&j(`The renderer eventMode default ('${Qt.defaultEventMode}') applies only to 2D containers; 3D nodes default to 'passive'. Set eventMode per node or group.`)),!this._inViewRect(e,t))return this._currentPick3D=null,!1;let r=this._view;return r.worldTransform.apply(this._scratchGlobal.set(e,t),this._scratchGlobal),r.screenToRay(this._scratchGlobal,this._scratchWorldRay,!0),this._currentPick3D=this._pickWithWorldRay(this._scratchWorldRay,this._lastHit)?this._lastHit.target:null,!0}_inViewRect(e,t){let r=this._view,o=r.width,s=r.height,i=(e+r.anchor.x*o)/o,n=(t+r.anchor.y*s)/s;return i>=0&&i<=1&&n>=0&&n<=1}_raycast(e,t){let r=this._view,o=r.worldTransform.applyInverse(e,this._scratchGlobal);if(!this._inViewRect(o.x,o.y))return null;r.screenToRay(e,this._scratchWorldRay,!0);let s=t??this._raycastHit;return this._pickWithWorldRay(this._scratchWorldRay,s)?(t||(this._raycastHit=_t()),s):null}_addInteractive(e){e._pickIndex===-1&&(e._pickIndex=this._interactiveList.push(e)-1,e._eventMode==="dynamic"&&this._changeDynamicCount(1))}_removeInteractive(e,t=e._eventMode==="dynamic"){let r=e._pickIndex;if(r===-1)return;let o=this._interactiveList,s=o.pop();s!==e&&(o[r]=s,s._pickIndex=r),e._pickIndex=-1,this._clearPickState(e),t&&this._changeDynamicCount(-1)}_changeDynamicCount(e){this._dynamicPickCount+=e;let t=this._dynamicPickCount>0?"dynamic":"static",r=this._view.eventMode;(r==="static"||r==="dynamic")&&r!==t&&(this._view.eventMode=t)}_clearPickState(e){this._currentPick3D===e&&(this._currentPick3D=null),this._movePick3D===e&&(this._movePick3D=null)}_pickWithWorldRay(e,t){let r=this._interactiveList,o=e.origin.x,s=e.origin.y,i=e.origin.z,n=this._clipVolumeCount>0?++Nl:0,a=1/0,c=null,l=null,u=!1;for(let h=0;h<r.length;h++){let d=r[h],m=d._hitVolumeResolved??d._getDefaultHitVolume();if(!m||d._worldVisible===0)continue;let f=d.worldTransform.elements;this._scratchCenter.set(f[12],f[13],f[14]);let p=pa(m)*d._getWorldScaleSq();if(e.distanceSqToPoint(this._scratchCenter)>p||n!==0&&!this._passesClipPrefilter(d,e,n))continue;let g=this._toLocalRay(e,d._getInverseWorldTransform());if(ga(this._scratchLocalRay,m,this._scratchHit,a*g)<0)continue;this._scratchHit.point.applyAffineMatrix4(d.worldTransform,this._scratchWorldPoint);let _=this._scratchWorldPoint.x-o,w=this._scratchWorldPoint.y-s,v=this._scratchWorldPoint.z-i,x=Math.sqrt(_*_+w*w+v*v);if(x>=a)continue;let b=this._resolvePickTarget(d,this._scratchWorldPoint);b&&(a=x,c=b,l=d,u=this._scratchHit.triangleIndex!==-1,t.point.copyFrom(this._scratchWorldPoint),t.localPoint.copyFrom(this._scratchHit.point),t.normal.copyFrom(this._scratchHit.normal),t.uv.copyFrom(this._scratchHit.uv),t.triangleIndex=this._scratchHit.triangleIndex)}return c?(u?(l._getInverseWorldTransform().transpose(this._scratchNormalMatrix),t.normal.transformDirection(this._scratchNormalMatrix)):t.normal.set(0,0,0),t.target=c,t.distance=a,!0):!1}_toLocalRay(e,t){let r=this._scratchLocalRay;e.origin.applyAffineMatrix4(t,r.origin);let o=e.direction,s=t.elements,i=s[0]*o.x+s[4]*o.y+s[8]*o.z,n=s[1]*o.x+s[5]*o.y+s[9]*o.z,a=s[2]*o.x+s[6]*o.y+s[10]*o.z,c=Math.sqrt(i*i+n*n+a*a)||1,l=1/c;return r.direction.x=i*l,r.direction.y=n*l,r.direction.z=a*l,c}_resolvePickTarget(e,t=null){let r=t!==null&&this._clipVolumeCount>0,o=e.isInteractive()?e:null,s=e.parent;for(;s;){if(!s._interactiveChildren||s._eventMode==="none"||r&&s._hitVolumeInput!==null&&!this._clipContains(s,t))return null;o===null&&s.isInteractive()&&(o=s),s=s.parent}return o}_passesClipPrefilter(e,t,r){let o=e.parent;for(;o;){let s=o._hitVolumeInput!==null?o._hitVolumeResolved:null;if(s!==null){if(o._clipRayStamp!==r){o._clipRayStamp=r;let i=t.applyMatrix4(o._getInverseWorldTransform(),this._scratchClipRay);s instanceof te?o._clipRayHit=i.intersectBoxT(s)!==-1:s instanceof re?o._clipRayHit=i.intersectSphereT(s)!==-1:s instanceof k?o._clipRayHit=i.intersectBoxT(s.bounds3D)!==-1:o._clipRayHit=!0}if(!o._clipRayHit)return!1}o=o.parent}return!0}_clipContains(e,t){let r=e._hitVolumeResolved;if(r===null)return!0;let o=t.applyAffineMatrix4(e._getInverseWorldTransform(),this._scratchClipPoint);return r instanceof te||r instanceof re?r.containsPoint(o):r instanceof k?r.bounds3D.containsPoint(o):r.containsPoint===void 0||r.containsPoint(o)}_dispatch3DEvent(e,t){switch(e){case"pointerout":{let r=this._pointerRecords.get(t.pointerId),o=!1;if(r){r.lastEventTime=t.timeStamp;let s=r.overPath?co(r.overPath):null;if(r.overPath&&(this._releasePath(r.overPath),r.overPath=null),this._writeFields(t,s,null),s){let i=t.pointerType==="mouse"||t.pointerType==="pen";o=this._emit3DChain(t,"pointerout",s),i&&this._emit3DChain(t,"mouseout",s),this._emitEnterLeaveWalk(t,s,null,!1,i)}r.heldPressCount===0&&this._freePointerRecord(t.pointerId,r)}else this._writeFields(t,null,null);this._currentPick3D=null,o&&this._stopViewPropagation(t);return}case"pointerover":{let r=this._currentPick3D;if(!r){this._writeFields(t,null,null);return}let o=this._getPointerRecord(t.pointerId,t.timeStamp),s=t.pointerType==="mouse"||t.pointerType==="pen";this._writeFields(t,r,r);let i=this._emit3DChain(t,"pointerover",r);s&&this._emit3DChain(t,"mouseover",r),this._emitEnterLeaveWalk(t,r,null,!0,s),o.overPath&&this._releasePath(o.overPath),o.overPath=this._capturePath(r),i&&this._stopViewPropagation(t);return}case"pointerdown":{let r=this._currentPick3D,o=this._getPointerRecord(t.pointerId,t.timeStamp),s=t.button??0,i=o.pressPathByButton[s];i?this._releasePath(i):o.heldPressCount++,o.pressPathByButton[s]=r?this._capturePath(r):this._acquirePath(),o.clickToken=at,this._forwardToPick(t,e,r);return}case"pointermove":{let r=this._currentPick3D;this._movePickToken=t.nativeEvent,this._movePick3D=r;let o=this._pointerRecords.get(t.pointerId);if(!o&&r&&(o=this._getPointerRecord(t.pointerId,t.timeStamp)),o){o.lastEventTime=t.timeStamp;let s=o.overPath?co(o.overPath):null;if(s!==r){let i=t.pointerType==="mouse"||t.pointerType==="pen";s&&(this._writeFields(t,s,r),this._emit3DChain(t,"pointerout",s),i&&this._emit3DChain(t,"mouseout",s),this._isInChain(s,r)||this._emitEnterLeaveWalk(t,s,r,!1,i)),r&&(this._writeFields(t,r,r),this._emit3DChain(t,"pointerover",r),i&&this._emit3DChain(t,"mouseover",r),(!s||!this._isInChain(r,s))&&this._emitEnterLeaveWalk(t,r,s,!0,i)),o.overPath&&this._releasePath(o.overPath),o.overPath=r?this._capturePath(r):null}}this._forwardToPick(t,e,r);return}case"pointerup":{let r=this._currentPick3D,o=r?this._capturePath(r):null,s=!1;this._writeFields(t,r,r),r&&(s=this._emit3DChain(t,e,r,o)),this._reconcileRelease(t,o,!0),o&&this._releasePath(o),s&&this._stopViewPropagation(t);return}case"pointerupoutside":this._writeFields(t,null,null),this._reconcileRelease(t,null,!1);return;case"mouseupoutside":case"rightupoutside":case"touchendoutside":return;case"click":case"rightclick":case"tap":case"pointertap":{let r=this._pointerRecords.get(t.pointerId);if(r&&r.clickToken===t.nativeEvent){let o=r.clickTarget3D;if(this._writeFields(t,o,this._currentPick3D),!o)return;let s=t.detail;t.detail=r.clickDetail;let i;try{i=this._emit3DChain(t,e,o)}finally{t.detail=s}i&&this._stopViewPropagation(t);return}this._forwardToPick(t,e,this._currentPick3D);return}case"mousedown":case"rightdown":case"touchstart":case"mousemove":case"touchmove":case"mouseup":case"rightup":case"touchend":this._forwardToPick(t,e,this._currentPick3D);return;case"contextmenu":this._forwardToPick(t,e,this._currentPick3D);return}}_forwardToPick(e,t,r){this._writeFields(e,r,r),r&&this._emit3DChain(e,t,r)&&this._stopViewPropagation(e)}_reconcileRelease(e,t,r){let o=this._pointerRecords.get(e.pointerId);o&&(o.lastEventTime=e.timeStamp);let s=e.button??0,i=o?o.pressPathByButton[s]:null;if(!o||!i)return;let n=co(i);o.pressPathByButton[s]=null,o.heldPressCount--,this._releasePath(i);let a=n;n&&(t===null||!t.includes(n))&&(a=this._emitUpOutsideWalk(e,n,t)),r?(o.clickTarget3D=a,o.clickDetail=a?this._countClick(e.pointerId,s,a):0,o.clickToken=e.nativeEvent):o.heldPressCount===0&&this._freePointerRecord(e.pointerId,o)}_emitUpOutsideWalk(e,t,r){let o=e.pointerType,s=null,i="";o==="touch"?(s="touchendoutside",i="ontouchendoutside"):(o==="mouse"||o==="pen")&&(s=e.button===2?"rightupoutside":"mouseupoutside",i=e.button===2?"onrightupoutside":"onmouseupoutside");let n=Fe(e),a=e,c=a.type,l=e.target,u=e.currentTarget,h=n.target,d=n.currentTarget,m=e.path,f=e.eventPhase,p=e.propagationStopped,g=e.propagationImmediatelyStopped;e.propagationStopped=!1,e.propagationImmediatelyStopped=!1,e.eventPhase=ao,e.target=t,n.target=t;let _=t;try{for(;_&&(r===null||!r.includes(_));)_.isInteractive()&&(e.currentTarget=_,n.currentTarget=_,a.type="pointerupoutside",Te(_,"onpointerupoutside")?.call(_,e),de(_,"pointerupoutside",e),s&&(a.type=s,Te(_,i)?.call(_,e),de(_,s,e))),_=_.parent}finally{a.type=c,e.target=l,e.currentTarget=u,n.target=h,n.currentTarget=d,e.path=m,e.eventPhase=f,e.propagationStopped=p,e.propagationImmediatelyStopped=g}return _}_isInChain(e,t){let r=t;for(;r;){if(r===e)return!0;r=r.parent}return!1}_countClick(e,t,r){let o=performance.now(),s=this._clickHistories.get(e);s||(this._sweepClickHistories(o),s=this._clickHistoryPool.pop()??{byButton:[],lastClickTime:0},this._clickHistories.set(e,s)),s.lastClickTime=o;let i=s.byButton[t];return i||(i=s.byButton[t]={clickCount:0,target:null,timeStamp:0}),i.target===r&&o-i.timeStamp<xa?i.clickCount++:i.clickCount=1,i.target=r,i.timeStamp=o,i.clickCount}_sweepClickHistories(e){for(let[t,r]of this._clickHistories)if(e-r.lastClickTime>=xa){let o=r.byButton;for(let s=0;s<o.length;s++){let i=o[s];i&&(i.clickCount=0,i.target=null,i.timeStamp=0)}this._clickHistoryPool.push(r),this._clickHistories.delete(t)}}_stopViewPropagation(e){e.propagationStopped=!0,e.propagationImmediatelyStopped=!0}_getPointerRecord(e,t){let r=this._pointerRecords.get(e);return r||(this._sweepStaleRecords(t),r=this._recordPool.pop()??{pressPathByButton:[],heldPressCount:0,overPath:null,lastEventTime:0,clickTarget3D:null,clickDetail:0,clickToken:at},this._pointerRecords.set(e,r)),r.lastEventTime=t,r}_sweepStaleRecords(e){for(let[t,r]of this._pointerRecords)e-r.lastEventTime>=Gl&&this._freePointerRecord(t,r)}_freePointerRecord(e,t){this._pointerRecords.delete(e);let r=t.pressPathByButton;for(let o=0;o<r.length;o++){let s=r[o];s&&(this._releasePath(s),r[o]=null)}t.heldPressCount=0,t.overPath&&(this._releasePath(t.overPath),t.overPath=null),t.clickTarget3D=null,t.clickDetail=0,t.clickToken=at,this._recordPool.push(t)}_acquirePath(){return this._pathPool.pop()??[]}_releasePath(e){e.length=0,this._pathPool.push(e)}_capturePath(e){let t=this._acquirePath(),r=e;for(;r;)t.push(r),r=r.parent;return t.reverse(),t}_writeFields(e,t,r){let o=Fe(e);r!==null&&ma(this._lastHit,o.hit),o.hasHit=r!==null,o.target=t,o.token=e.nativeEvent}_emit3DChain(e,t,r,o){let s=Fe(e),i=e,n=i.type,a=e.target,c=e.currentTarget,l=s.currentTarget,u=e.path,h=e.eventPhase,d=e.propagationStopped,m=e.propagationImmediatelyStopped;e.propagationStopped=!1,e.propagationImmediatelyStopped=!1,i.type=t,e.target=r;let{onKey:f,captureKey:p}=va[t],g=o==null,_=o??this._capturePath(r);e.path=_;let w=!1;try{e.eventPhase=zl;for(let v=0,x=_.length-1;v<x;v++){let b=_[v];if(b.isInteractive()&&(e.currentTarget=b,s.currentTarget=b,Te(b,f)?.call(b,e),de(b,p,e),e.propagationStopped||e.propagationImmediatelyStopped)){w=!0;break}}if(!w&&r.isInteractive()&&(e.eventPhase=ya,e.currentTarget=r,s.currentTarget=r,Te(r,f)?.call(r,e),de(r,p,e),de(r,t,e),(e.propagationStopped||e.propagationImmediatelyStopped)&&(w=!0)),!w){e.eventPhase=ao;for(let v=_.length-2;v>=0;v--){let x=_[v];if(x.isInteractive()&&(e.currentTarget=x,s.currentTarget=x,Te(x,f)?.call(x,e),de(x,t,e),e.propagationStopped||e.propagationImmediatelyStopped)){w=!0;break}}}}finally{g&&this._releasePath(_),i.type=n,e.target=a,e.currentTarget=c,s.currentTarget=l,e.path=u,e.eventPhase=h,e.propagationStopped=d,e.propagationImmediatelyStopped=m}return w}_emitEnterLeaveWalk(e,t,r,o,s){let i=o?"pointerenter":"pointerleave",n=o?"pointerentercapture":"pointerleavecapture",a=o?"onpointerenter":"onpointerleave",c=o?"mouseenter":"mouseleave",l=o?"mouseentercapture":"mouseleavecapture",u=o?"onmouseenter":"onmouseleave",h=Fe(e),d=e,m=d.type,f=e.target,p=e.currentTarget,g=e.path,_=e.eventPhase,w=e.propagationStopped,v=e.propagationImmediatelyStopped,x=h.target,b=h.currentTarget;e.propagationStopped=!1,e.propagationImmediatelyStopped=!1,e.eventPhase=ya;let T=t;try{for(;T&&(o?T!==r:!this._isInChain(T,r));)T.isInteractive()&&(h.target=T,h.currentTarget=T,e.target=T,e.currentTarget=T,d.type=i,Te(T,a)?.call(T,e),de(T,n,e),de(T,i,e),s&&(d.type=c,Te(T,u)?.call(T,e),de(T,l,e),de(T,c,e))),T=T.parent}finally{h.target=x,h.currentTarget=b,d.type=m,e.target=f,e.currentTarget=p,e.path=g,e.eventPhase=_,e.propagationStopped=w,e.propagationImmediatelyStopped=v}}_dispatchGlobalMove(e){if(!this.enableGlobalMoveEvents)return;let t=this._interactiveList;if(t.length===0)return;let r=this._movePickToken===e.nativeEvent?this._movePick3D:null;this._writeFields(e,r,r);let o=Fe(e),s=e.pointerType,i=null,n="";s==="touch"?(i="globaltouchmove",n="onglobaltouchmove"):(s==="mouse"||s==="pen")&&(i="globalmousemove",n="onglobalmousemove");let a=e,c=a.type,l=e.currentTarget,u=o.currentTarget,h=e.eventPhase,d=e.propagationStopped,m=e.propagationImmediatelyStopped;e.propagationStopped=!1,e.propagationImmediatelyStopped=!1,e.eventPhase=ao;try{for(let f=0;f<t.length;f++){let p=t[f],g=p._events;g.globalpointermove===void 0&&!p.onglobalpointermove&&(i===null||g[i]===void 0&&!Te(p,n))||p.isInteractive()&&p._worldVisible!==0&&this._resolvePickTarget(p)&&(e.currentTarget=p,o.currentTarget=p,a.type="globalpointermove",Te(p,"onglobalpointermove")?.call(p,e),de(p,"globalpointermove",e),i&&(a.type=i,Te(p,n)?.call(p,e),de(p,i,e)))}}finally{a.type=c,e.currentTarget=l,o.currentTarget=u,e.eventPhase=h,e.propagationStopped=d,e.propagationImmediatelyStopped=m}}};function xt(e){let t=!1,r=e.parent;for(;r;){let o=r._eventMode;if(o==="none"||!r._interactiveChildren)return 0;(o==="static"||o==="dynamic")&&(t=!0),r=r.parent}return t?2:1}function ho(e,t,r){let o=e.children;for(let s=0;s<o.length;s++){let i=o[s],n=i._eventMode;if(n==="none")continue;let a=n==="static"||n==="dynamic";(a||n==="auto"||r&&i._hasPickVolume())&&t._addInteractive(i),i._interactiveChildren&&ho(i,t,r||a)}}function uo(e,t){let r=e.children;for(let o=0;o<r.length;o++){let s=r[o];s._pickIndex!==-1&&t._removeInteractive(s),s._eventMode!=="none"&&s._interactiveChildren&&uo(s,t)}}function Ta(e,t){let r=e.children;for(let o=0;o<r.length;o++){let s=r[o],i=s._eventMode;i!=="none"&&(i==="static"||i==="dynamic"||(i!=="auto"&&s._hasPickVolume()&&t._addInteractive(s),s._interactiveChildren&&Ta(s,t)))}}function Ca(e,t){let r=e.children;for(let o=0;o<r.length;o++){let s=r[o],i=s._eventMode;i!=="none"&&(i==="static"||i==="dynamic"||(i!=="auto"&&s._pickIndex!==-1&&t._removeInteractive(s),s._interactiveChildren&&Ca(s,t)))}}var Sa={onclick:null,oncontextmenu:null,onmousedown:null,onmouseenter:null,onmouseleave:null,onmousemove:null,onglobalmousemove:null,onmouseout:null,onmouseover:null,onmouseup:null,onmouseupoutside:null,onpointercancel:null,onpointerdown:null,onpointerenter:null,onpointerleave:null,onpointermove:null,onglobalpointermove:null,onpointerout:null,onpointerover:null,onpointertap:null,onpointerup:null,onpointerupoutside:null,onrightclick:null,onrightdown:null,onrightup:null,onrightupoutside:null,ontap:null,ontouchcancel:null,ontouchend:null,ontouchendoutside:null,ontouchmove:null,onglobaltouchmove:null,ontouchstart:null,onwheel:null,_eventMode:void 0,get eventMode(){return this._eventMode??"passive"},set eventMode(e){let t=this._eventMode??"passive";if(this._eventMode=e,!this._view3d||e===t)return;let r=this._view3d.events,o=t==="dynamic",s=-1,i=!1;e!=="none"&&(this._isPickCandidate()||this._hasPickVolume())&&(s=xt(this),s!==0&&(i=this._isPickCandidate()||s===2));let n=this._pickIndex!==-1;i!==n?i?r._addInteractive(this):r._removeInteractive(this,o):n&&o!==(e==="dynamic")&&r._changeDynamicCount(e==="dynamic"?1:-1);let a=t==="static"||t==="dynamic",c=e==="static"||e==="dynamic",l=t==="none"||!this._interactiveChildren,u=e==="none"||!this._interactiveChildren;a===c&&l===u||l&&u||this.children.length===0||(s===-1&&(s=xt(this)),s!==0&&(u?uo(this,r):l?ho(this,r,c||s===2):s!==2&&(c?Ta(this,r):Ca(this,r))))},get interactive(){return this.isInteractive()},set interactive(e){this.eventMode=e?"static":"passive"},isInteractive(){return this._eventMode==="static"||this._eventMode==="dynamic"},_isPickCandidate(){return this._eventMode==="static"||this._eventMode==="dynamic"||this._eventMode==="auto"},_pickIndex:-1,_hasPickVolume(){return this._hitVolumeInput!==null||this._getDefaultHitVolume()!==null},_interactiveChildren:!0,get interactiveChildren(){return this._interactiveChildren},set interactiveChildren(e){let t=this._interactiveChildren;if(this._interactiveChildren=e,!this._view3d||e===t||this.children.length===0||this._eventMode==="none")return;let r=xt(this);if(r===0)return;let o=this._view3d.events;e?ho(this,o,this.isInteractive()||r===2):uo(this,o)},cursor:null,_hitVolumeInput:null,_hitVolumeResolved:null,_clipRayStamp:0,_clipRayHit:!1,get hitVolume(){return this._hitVolumeInput},set hitVolume(e){let t=this._hitVolumeInput!==null;this._hitVolumeInput=e,this._hitVolumeResolved=ar(this,e),this._view3d&&(t!==(e!==null)&&(this._view3d.events._clipVolumeCount+=e!==null?1:-1),!(this._eventMode!==void 0&&this._eventMode!=="passive")&&(this._hasPickVolume()&&xt(this)===2?this._view3d.events._addInteractive(this):this._view3d.events._removeInteractive(this)))},_getDefaultHitVolume(){return null},_invWorldTransform:null,_invWorldTransformId:-1,_worldScaleSq:0,_worldScaleSqId:-1,_getInverseWorldTransform(){return this._invWorldTransform===null&&(this._invWorldTransform=new Y,this._invWorldTransformId=-1),this._invWorldTransformId!==this._worldTransformId&&(this._invWorldTransform.getInverse(this.worldTransform),this._invWorldTransformId=this._worldTransformId),this._invWorldTransform},_getWorldScaleSq(){return this._worldScaleSqId!==this._worldTransformId&&(this._worldScaleSq=this.worldTransform.getMaxSingularValueSq(),this._worldScaleSqId=this._worldTransformId),this._worldScaleSq}};var Da={containsPoint(e){return this.events._containsPoint(e.x,e.y)},get cursor(){return this.events._cursor},set cursor(e){this.events._cursor=e},get hitArea(){return this.events._hitAreaShape!==null?this.events._hitAreaProxy:null},set hitArea(e){e!==this.events._hitAreaProxy&&(this.events._hitAreaShape=e??null)},raycast(e,t){return this.events._raycast(e,t)}};function ne(e,t){return Number.isFinite(e)?Math.max(t,Math.floor(e)):t}var Qe=class Pa extends k{static defaultOptions={...k.defaultOptions,radius:.5,height:2,radialSegments:32,heightSegments:8};constructor(t={}){let r={...Pa.defaultOptions,...t},{radius:o,height:s}=r,i=ne(r.radialSegments,3),n=ne(r.heightSegments,1),a=Math.max(1,Math.ceil(i/2)),c=Math.max(0,s-2*o),l=c*.5,u=1/(c+2*o),h=o*u,d=c*u,m=1/i,f=1/n,p=1/a,g=i+1,_=new Float32Array(g),w=new Float32Array(g),v=Math.PI*2*m;for(let F=0;F<g;F++){let K=F*v;_[F]=Math.sin(K),w[F]=Math.cos(K)}let x=a,b=n+1,T=a,P=x+b+T,I=P-1,y=P*g,C=(I-1)*i*6,S=new Float32Array(y*3),D=new Float32Array(y*3),M=new Float32Array(y*2),B=new(y>65536?Uint32Array:Uint16Array)(C),A=0,O=0,L=0,U=0;for(let F=0;F<a;F++){let K=F*p,E=(1-K)*(Math.PI/2),R=h*K,V=Math.cos(E),N=Math.sin(E),z=V*o,Q=N*o+l;for(let q=0;q<=i;q++){let J=q*m,ee=w[q],ce=_[q];S[A++]=z*ee,S[A++]=Q,S[A++]=z*ce,D[O++]=V*ee,D[O++]=N,D[O++]=V*ce,M[L++]=J,M[L++]=R}}for(let F=0;F<=n;F++){let K=F*f,E=l-K*c,R=h+K*d;for(let V=0;V<=i;V++){let N=V*m,z=w[V],Q=_[V];S[A++]=o*z,S[A++]=E,S[A++]=o*Q,D[O++]=z,D[O++]=0,D[O++]=Q,M[L++]=N,M[L++]=R}}for(let F=1;F<=a;F++){let K=F*p,E=K*(Math.PI/2),R=h+d+h*K,V=Math.cos(E),N=Math.sin(E),z=V*o,Q=-N*o-l;for(let q=0;q<=i;q++){let J=q*m,ee=w[q],ce=_[q];S[A++]=z*ee,S[A++]=Q,S[A++]=z*ce,D[O++]=V*ee,D[O++]=-N,D[O++]=V*ce,M[L++]=J,M[L++]=R}}let X=I-1;for(let F=0;F<I;F++){let K=F===0,E=F===X;for(let R=0;R<i;R++){let V=F*g+R,N=V+1,z=V+g,Q=z+1;K||(B[U++]=V,B[U++]=N,B[U++]=z),E||(B[U++]=N,B[U++]=Q,B[U++]=z)}}super({...r,positions:S,normals:D,uvs:M,indices:B})}};function Pr(e,t,r,o,s,i){let n=ne(o,3),a=ne(s,1),c=r*.5,l=(t-e)/r,u=1/Math.sqrt(1+l*l),h=l*u,d=1/n,m=1/a,f=n+1,p=new Float32Array(f),g=new Float32Array(f),_=Math.PI*2*d;for(let E=0;E<f;E++){let R=E*_;p[E]=Math.sin(R),g[E]=Math.cos(R)}let w=e===0,v=t===0,x=f*(a+1),b=n*a*6-((w?n*3:0)+(v?n*3:0)),T=!i&&!w,P=!i&&!v,I=T?f+1:0,y=P?f+1:0,C=T?n*3:0,S=P?n*3:0,D=x+I+y,M=b+C+S,B=new Float32Array(D*3),A=new Float32Array(D*3),O=new Float32Array(D*2),L=new(D>65536?Uint32Array:Uint16Array)(M),U=0,X=0,F=0,K=0;for(let E=0;E<=a;E++){let R=E*m,V=R*(t-e)+e,N=c-R*r;for(let z=0;z<=n;z++){let Q=z*d,q=p[z],J=g[z];B[U++]=V*J,B[U++]=N,B[U++]=V*q,A[X++]=J*u,A[X++]=h,A[X++]=q*u,O[F++]=Q,O[F++]=R}}for(let E=0;E<a;E++){let R=w&&E===0,V=v&&E===a-1;for(let N=0;N<n;N++){let z=E*f+N,Q=z+1,q=z+f,J=q+1;R||(L[K++]=z,L[K++]=Q,L[K++]=q),V||(L[K++]=Q,L[K++]=J,L[K++]=q)}}if(T){let E=U/3;B[U++]=0,B[U++]=c,B[U++]=0,A[X++]=0,A[X++]=1,A[X++]=0,O[F++]=.5,O[F++]=.5;for(let R=0;R<=n;R++){let V=g[R],N=p[R];B[U++]=e*V,B[U++]=c,B[U++]=e*N,A[X++]=0,A[X++]=1,A[X++]=0,O[F++]=V*.5+.5,O[F++]=N*.5+.5}for(let R=0;R<n;R++)L[K++]=E,L[K++]=E+R+2,L[K++]=E+R+1}if(P){let E=U/3;B[U++]=0,B[U++]=-c,B[U++]=0,A[X++]=0,A[X++]=-1,A[X++]=0,O[F++]=.5,O[F++]=.5;for(let R=0;R<=n;R++){let V=g[R],N=p[R];B[U++]=t*V,B[U++]=-c,B[U++]=t*N,A[X++]=0,A[X++]=-1,A[X++]=0,O[F++]=V*.5+.5,O[F++]=N*.5+.5}for(let R=0;R<n;R++)L[K++]=E,L[K++]=E+R+1,L[K++]=E+R+2}return{positions:B,normals:A,uvs:O,indices:L}}var yt=class Ia extends k{static defaultOptions={...k.defaultOptions,radius:1,height:2,radialSegments:32,heightSegments:1,openEnded:!1};constructor(t={}){let r={...Ia.defaultOptions,...t},{radius:o,height:s,radialSegments:i,heightSegments:n,openEnded:a}=r,c=Pr(0,o,s,i,n,a);super({...r,...c})}};var mo=class Ba extends k{static defaultOptions={...k.defaultOptions,width:1,height:1,depth:1,widthSegments:1,heightSegments:1,depthSegments:1};constructor(t={}){let r={...Ba.defaultOptions,...t},{width:o,height:s,depth:i}=r,n=ne(r.widthSegments,1),a=ne(r.heightSegments,1),c=ne(r.depthSegments,1),l=o/2,u=s/2,h=i/2,d=2*((n+1)*(a+1))+2*((n+1)*(c+1))+2*((c+1)*(a+1)),m=2*(n*a*6)+2*(n*c*6)+2*(c*a*6),f=new Float32Array(d*3),p=new Float32Array(d*3),g=new Float32Array(d*2),_=d<=65536?new Uint16Array(m):new Uint32Array(m),w={pos:0,nrm:0,uv:0,idx:0,vert:0},v=(b,T,P,I,y,C)=>{let S=w.vert,D=y+1,M=b[0][0],B=b[0][1],A=b[0][2],O=b[1][0],L=b[1][1],U=b[1][2],X=b[2][0],F=b[2][1],K=b[2][2],E=b[3][0],R=b[3][1],V=b[3][2],N=w.pos,z=w.nrm,Q=w.uv;for(let J=0;J<=C;J++){let ee=J/C,ce=M+(E-M)*ee,me=B+(R-B)*ee,be=A+(V-A)*ee,tt=O+(X-O)*ee,Ve=L+(F-L)*ee,Ue=U+(K-U)*ee;for(let Ge=0;Ge<=y;Ge++){let rt=Ge/y;f[N++]=ce+(tt-ce)*rt,f[N++]=me+(Ve-me)*rt,f[N++]=be+(Ue-be)*rt,p[z++]=T,p[z++]=P,p[z++]=I,g[Q++]=rt,g[Q++]=ee}}w.pos=N,w.nrm=z,w.uv=Q,w.vert=S+D*(C+1);let q=w.idx;for(let J=0;J<C;J++){let ee=S+J*D,ce=ee+D;for(let me=0;me<y;me++){let be=ee+me,tt=be+1,Ve=ce+me,Ue=Ve+1;_[q++]=be,_[q++]=tt,_[q++]=Ue,_[q++]=be,_[q++]=Ue,_[q++]=Ve}}w.idx=q};v([[-l,-u,h],[l,-u,h],[l,u,h],[-l,u,h]],0,0,1,n,a),v([[l,-u,-h],[-l,-u,-h],[-l,u,-h],[l,u,-h]],0,0,-1,n,a),v([[-l,u,h],[l,u,h],[l,u,-h],[-l,u,-h]],0,1,0,n,c),v([[-l,-u,-h],[l,-u,-h],[l,-u,h],[-l,-u,h]],0,-1,0,n,c),v([[l,-u,h],[l,-u,-h],[l,u,-h],[l,u,h]],1,0,0,c,a),v([[-l,-u,-h],[-l,-u,h],[-l,u,h],[-l,u,-h]],-1,0,0,c,a);let x=r.bounds3D??new te(new H(-l,-u,-h),new H(l,u,h));super({...r,bounds3D:x,positions:f,normals:p,uvs:g,indices:_})}};var fo=class Ma extends k{static defaultOptions={...k.defaultOptions,radiusTop:1,radiusBottom:1,height:2,radialSegments:32,heightSegments:1,openEnded:!1};constructor(t={}){let r={...Ma.defaultOptions,...t},{radiusTop:o,radiusBottom:s,height:i,radialSegments:n,heightSegments:a,openEnded:c}=r,l=Pr(o,s,i,n,a,c);super({...r,...l})}};var po=class Ra extends k{static defaultOptions={...k.defaultOptions,radius:1,widthSegments:32,heightSegments:16};constructor(t={}){let r={...Ra.defaultOptions,...t},{radius:o}=r,s=ne(r.widthSegments,3),i=ne(r.heightSegments,2),n=(s+1)*(i+1),a=(i-1)*s*2,c=new Float32Array(n*3),l=new Float32Array(n*3),u=new Float32Array(n*2),h=n<=65536?new Uint16Array(a*3):new Uint32Array(a*3),d=new Float64Array(i+1),m=new Float64Array(i+1);for(let x=0;x<=i;x++){let b=x/i*Math.PI;d[x]=Math.sin(b),m[x]=Math.cos(b)}let f=new Float64Array(s+1),p=new Float64Array(s+1);for(let x=0;x<=s;x++){let b=x/s*Math.PI*2;f[x]=Math.sin(b),p[x]=Math.cos(b)}let g=0,_=0;for(let x=0;x<=i;x++){let b=x/i,T=d[x],P=m[x];for(let I=0;I<=s;I++){let y=I/s,C=f[I],S=T*p[I],D=P,M=T*C;c[g]=S*o,c[g+1]=D*o,c[g+2]=M*o,l[g]=S,l[g+1]=D,l[g+2]=M,g+=3,u[_]=y,u[_+1]=b,_+=2}}let w=s+1,v=0;for(let x=0;x<i;x++)for(let b=0;b<s;b++){let T=x*w+b,P=T+1,I=T+w,y=I+1;x!==0&&(h[v]=T,h[v+1]=P,h[v+2]=I,v+=3),x!==i-1&&(h[v]=P,h[v+1]=y,h[v+2]=I,v+=3)}super({...r,positions:c,normals:l,uvs:u,indices:h})}};var Lt=class Aa extends k{static defaultOptions={...k.defaultOptions,radius:1,tube:.4,radialSegments:12,tubularSegments:48,arc:Math.PI*2,thetaStart:0,thetaLength:Math.PI*2};constructor(t={}){let r={...Aa.defaultOptions,...t},{radius:o,tube:s,arc:i,thetaStart:n,thetaLength:a}=r,c=ne(r.radialSegments,3),l=ne(r.tubularSegments,3),u=(c+1)*(l+1),h=c*l*6,d=new Float32Array(u*3),m=new Float32Array(u*3),f=new Float32Array(u*2),p=u>65536?new Uint32Array(h):new Uint16Array(h),g=new Float64Array(l+1),_=new Float64Array(l+1);for(let P=0;P<=l;P++){let I=P/l*i;g[P]=Math.cos(I),_[P]=Math.sin(I)}let w=0,v=0,x=0;for(let P=0;P<=c;P++){let I=n+P/c*a,y=Math.cos(I),C=Math.sin(I),S=P/c,D=o+s*y,M=s*C;for(let B=0;B<=l;B++){let A=g[B],O=_[B];d[w++]=D*A,d[w++]=M,d[w++]=D*O,m[v++]=y*A,m[v++]=C,m[v++]=y*O,f[x++]=B/l,f[x++]=S}}let b=l+1,T=0;for(let P=1;P<=c;P++)for(let I=1;I<=l;I++){let y=b*P+I-1,C=b*(P-1)+I-1,S=b*(P-1)+I,D=b*P+I;p[T++]=y,p[T++]=D,p[T++]=C,p[T++]=C,p[T++]=D,p[T++]=S}super({...r,positions:d,normals:m,uvs:f,indices:p})}};var Fa={name:"effectFxh",attributes:{aPosition:"float32x2"},interStage:{vUv:"vec2<f32>"},bindings:{fxh:{uFxClip:"vec4<f32>",uFxTexel:"vec4<f32>",uFxInputClamp:"vec4<f32>",uFxInput2Clamp:"vec4<f32>"}},gpu:{header:`
fn linearDepth(d: f32) -> f32 {
  let n = fxh.uFxClip.x;
  let f = fxh.uFxClip.y;
  let z = d * 2.0 - 1.0;
  return 2.0 * n * f / (f + n - z * (f - n));
}
fn texel() -> vec2<f32> {
  return fxh.uFxTexel.xy;
}
fn viewTexel() -> vec2<f32> {
  return fxh.uFxTexel.xy * fxh.uFxTexel.w;
}
fn fxInputUv(uv: vec2<f32>, clampRect: vec4<f32>) -> vec2<f32> {
  return clamp(uv * (clampRect.xy + clampRect.zw), clampRect.xy, clampRect.zw);
}
`},gl:{header:`
float linearDepth(float d) {
  float n = uFxClip.x;
  float f = uFxClip.y;
  float z = d * 2.0 - 1.0;
  return 2.0 * n * f / (f + n - z * (f - n));
}
vec2 texel() {
  return uFxTexel.xy;
}
vec2 viewTexel() {
  return uFxTexel.xy * uFxTexel.w;
}
vec2 fxInputUv(vec2 uv, vec4 clampRect) {
  return clamp(uv * (clampRect.xy + clampRect.zw), clampRect.xy, clampRect.zw);
}
`}},La={name:"effectColorRead",bindings:{fx:{uTexture:"texture_2d<f32>",uTextureSampler:"sampler"}},gpu:{header:`
fn sampleColor(uv: vec2<f32>) -> vec4<f32> {
  return textureSampleLevel(uTexture, uTextureSampler, fxInputUv(uv, fxh.uFxInputClamp), 0.0);
}
fn sampleColorLod(uv: vec2<f32>, lod: f32) -> vec4<f32> {
  return textureSampleLevel(uTexture, uTextureSampler, fxInputUv(uv, fxh.uFxInputClamp), lod);
}
fn inputTexel() -> vec2<f32> {
  return 1.0 / (vec2<f32>(textureDimensions(uTexture, 0)) * (fxh.uFxInputClamp.xy + fxh.uFxInputClamp.zw));
}
`},gl:{header:`
vec4 sampleColor(vec2 uv) {
  return textureLod(uTexture, fxInputUv(uv, uFxInputClamp), 0.0);
}
vec4 sampleColorLod(vec2 uv, float lod) {
  return textureLod(uTexture, fxInputUv(uv, uFxInputClamp), lod);
}
vec2 inputTexel() {
  return 1.0 / (vec2(textureSize(uTexture, 0)) * (uFxInputClamp.xy + uFxInputClamp.zw));
}
`}},Ea={name:"effectColor2Read",bindings:{fx:{uTexture2:"texture_2d<f32>",uTexture2Sampler:"sampler"}},gpu:{header:`
fn sampleColor2(uv: vec2<f32>) -> vec4<f32> {
  return textureSampleLevel(uTexture2, uTexture2Sampler, fxInputUv(uv, fxh.uFxInput2Clamp), 0.0);
}
`},gl:{header:`
vec4 sampleColor2(vec2 uv) {
  return textureLod(uTexture2, fxInputUv(uv, uFxInput2Clamp), 0.0);
}
`}},ka={name:"effectDepthRead",bindings:{fx:{uFxDepthTexture:"texture_depth_2d"}},gpu:{header:`
fn fxDepthContent() -> vec2<f32> {
  return round(camera.uViewportUVScale * vec2<f32>(textureDimensions(uFxDepthTexture, 0)));
}
fn depthTexel() -> vec2<f32> {
  return 1.0 / fxDepthContent();
}
fn sampleDepth(uv: vec2<f32>) -> f32 {
  let content = fxDepthContent();
  let coord = min(vec2<i32>(clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)) * content), vec2<i32>(content) - 1);
  return textureLoad(uFxDepthTexture, coord, 0);
}
fn viewPos(uv: vec2<f32>) -> vec3<f32> {
  let lz = linearDepth(sampleDepth(uv));
  let ndc = uv * 2.0 - 1.0;
  return vec3<f32>(ndc.x * lz / fxh.uFxClip.z, ndc.y * lz / fxh.uFxClip.w, -lz);
}
`}},Oa={name:"effectDepthRead",bindings:{fx:{uFxDepthTexture:"texture_2d<f32>"}},gl:{header:`
vec2 fxDepthContent() {
  return round(uViewportUVScale * vec2(textureSize(uFxDepthTexture, 0)));
}
vec2 depthTexel() {
  return 1.0 / fxDepthContent();
}
float sampleDepth(vec2 uv) {
  vec2 content = fxDepthContent();
  ivec2 coord = min(ivec2(clamp(uv, 0.0, 1.0) * content), ivec2(content) - 1);
  return texelFetch(uFxDepthTexture, coord, 0).r;
}
vec3 viewPos(vec2 uv) {
  float lz = linearDepth(sampleDepth(uv));
  vec2 ndc = uv * 2.0 - 1.0;
  return vec3(ndc.x * lz / uFxClip.z, ndc.y * lz / uFxClip.w, -lz);
}
`}},Va={bindGroups:[{name:"global",ubo:!0},"camera","fx","fxh"],gpu:`
{{header}}

@vertex
fn mainVertex(input: VertexInput) -> VertexOutput {
  var output: VertexOutput;
  output.position = vec4<f32>(input.aPosition, 0.0, 1.0);
  let uv = input.aPosition * 0.5 + 0.5;
  output.vUv = vec2<f32>(uv.x, mix(uv.y, 1.0 - uv.y, fxh.uFxTexel.z));
  return output;
}

@fragment
fn mainFragment(input: FragmentInput) -> @location(0) vec4<f32> {
  let fxColor = effect(input.vUv);
  var finalColor = fxColor.rgb;
  {{fragmentEnd}}
  return vec4<f32>(finalColor, fxColor.a);
}
`,gl:{vertex:`#version 300 es

{{header}}

void main() {
  vec2 uv = aPosition * 0.5 + 0.5;
  vUv = vec2(uv.x, mix(uv.y, 1.0 - uv.y, uFxTexel.z));
  gl_Position = vec4(aPosition, 0.0, 1.0);
}
`,fragment:`#version 300 es

{{header}}

out vec4 fragColor;

void main() {
  vec4 fxColor = effect(vUv);
  vec3 finalColor = fxColor.rgb;
  {{end}}
  fragColor = vec4(finalColor, fxColor.a);
}
`}};var Na={gpu:"fn effect(uv: vec2<f32>) -> vec4<f32> { return sampleColor(uv); }",gl:"vec4 effect(vec2 uv) { return sampleColor(uv); }"},Ua=new WeakMap,Hl=0;function ql(e,t){let r=Ua.get(e);if(r)return r;let o=Object.create(null);if(t)for(let s in t.uniformStructures)o[s]=t.uniformStructures[s].type;return r={name:`effectFragment:${Hl++}`,bindings:{fx:o},gpu:{header:e.gpu},gl:{header:e.gl}},Ua.set(e,r),r}function Kl(e,t){let r={};e!==null&&Object.keys(e.uniformStructures).length>0&&(r.fx=e),t.color&&(r.uTexture=Z.WHITE.source,r.uTextureSampler=new Pt({scaleMode:"linear",addressMode:"clamp-to-edge"})),t.color2&&(r.uTexture2=Z.WHITE.source,r.uTexture2Sampler=new Pt({scaleMode:"linear",addressMode:"clamp-to-edge"})),t.depth&&(r.uFxDepthTexture=rr);let o=new ut(r);return{group:o,color:t.color?{group:o,slot:"uTexture"}:null,color2:t.color2?{group:o,slot:"uTexture2"}:null,depth:t.depth?{group:o,slot:"uFxDepthTexture"}:null}}var Ga=[0,0,1,1],Le=class extends he{_fragment;_uniforms;_reads;_writes;_extraBits;_isWebGL;_state;_fxBindGroup;_fxhBindGroup;_fxhUniforms;_colorBinding;_color2Binding;_depthBinding;_shader=null;_destroyed=!1;constructor(e){super({renderer:e.renderer,name:e.label??"fullscreen",bit:G.NONE}),this._fragment=e.fragment,this._uniforms=e.uniforms??null,this._reads=e.reads??{},this._writes=e.writes,this._extraBits=e.extraBits??[],this._isWebGL="gl"in e.renderer;let t=new dt;t.depthTest=!1,t.depthMask=!1,t.culling=!1,t.blend=this._writes===null||e.blendMode!==void 0,this._writes!==null&&e.blendMode&&(t.blendMode=e.blendMode),this._state=t;let r=Kl(this._uniforms,this._reads);this._fxBindGroup=r.group,this._colorBinding=r.color,this._color2Binding=r.color2,this._depthBinding=r.depth,this._fxhUniforms=new ge({uFxClip:{value:new Float32Array(4),type:"vec4<f32>"},uFxTexel:{value:new Float32Array(4),type:"vec4<f32>"},uFxInputClamp:{value:new Float32Array(Ga),type:"vec4<f32>"},uFxInput2Clamp:{value:new Float32Array(Ga),type:"vec4<f32>"}}),this._fxhBindGroup=new ut({fxh:this._fxhUniforms})}setup(e){this._reads.color&&e.sample(this._reads.color,this._colorBinding),this._reads.color2&&e.sample(this._reads.color2,this._color2Binding),this._reads.depth&&e.sample(this._reads.depth,this._depthBinding),this._writes?e.writeColor(this._writes):(e.writeColor(e.defaultColor),e.writeDepth(e.defaultDepth))}render(e){this._shader||this._compile(),this._updateHeaderUniforms(e),this._shader.groups[0]=e.globalBindGroup,this._shader.groups[1]=st(e.view3d.camera).bindGroup,this._shader.groups[2]=this._fxBindGroup,this._shader.groups[3]=this._fxhBindGroup,this.pipe.renderGeometry(bs(),this._shader,this._state)}_updateHeaderUniforms(e){let t=e.view3d.camera,r=st(t).projection.elements,o=this._fxhUniforms.uniforms.uFxClip;o[0]=t.near,o[1]=t.far,o[2]=r[0],o[3]=this._isWebGL?r[5]:-r[5];let s=this._fxhUniforms.uniforms.uFxTexel;s[0]=1/e.activeViewport.width,s[1]=1/e.activeViewport.height;let i=e.renderer.renderTarget.isFrontFaceInverted();s[2]=(this._isWebGL?0:1)^(i!==e.defaultFrontFaceInverted?1:0),s[3]=e.activeViewport.width/e.viewport.width;let n=e.view3d._graph;this._reads.color&&n._inputClamp(this._reads.color,e,this._fxhUniforms.uniforms.uFxInputClamp),this._reads.color2&&n._inputClamp(this._reads.color2,e,this._fxhUniforms.uniforms.uFxInput2Clamp),this._fxhUniforms.update()}_compile(){let e=[Fa];this._reads.color&&e.push(La),this._reads.color2&&e.push(Ea),this._reads.depth&&e.push(this._isWebGL?Oa:ka),e.push(ql(this._fragment,this._uniforms),...this._extraBits),this._shader=this.pipe.renderer.material3d.compilePassShader(e,Va)}destroy(){this._destroyed||(this._destroyed=!0,this._shader?.destroy(),this._shader=null,this._fxBindGroup.destroy(),this._fxhBindGroup.destroy())}};var za=class extends Le{constructor(e){super({renderer:e.renderer,label:"output",fragment:Na,reads:{color:e.source},writes:e.writes??null,extraBits:Vs(e.toneMapping)})}};var Ir=class{enabled;requiredOutputs;constructor(e={}){this.enabled=e.enabled??!0}destroy(){}};var Ha=/\b(?:sampleDepth|viewPos|depthTexel)\s*\(/,Et=class extends Ir{stage;inputMips=!1;fragment;uniforms=null;constructor(e={}){super(e),this.stage=e.stage??"beforeToneMapping"}writeLane(e,t,r,o){e.uniforms[t][r]=o,e.update()}build(e,t){let r=this.fragment;if(!r)throw new Error(`${this.constructor.name}: provide a \`fragment\` or override \`build()\`.`);let o=Ha.test(r.gpu)||Ha.test(r.gl);e.addPass(new Le({renderer:t.renderer,label:this.constructor.name,fragment:r,uniforms:this.uniforms,reads:{color:t.input,depth:o?e.sceneDepth:void 0},writes:t.output}))}};var qa=class extends Ir{name;_options;constructor(e){super(e),this.name=e.name,this._options=e}get stage(){return this._options.stage??(this._options.camera?.renderTexture?"beforeOpaque":"afterOpaque")}build(e,t){let r=this._options;e.addPass(new we({renderer:t.renderer,name:r.name,description:r.description,descriptor:r.descriptor,sort:r.sort??"key",camera:r.camera}))}};var kt=class extends W{batch;constructor(e){let{size:t,parent:r,cull:o,instanceData:s,...i}=$(e);super({label:"BatchedMesh3D",...i}),this.batch=new Cr({size:t,renderData:this,instanceData:s}),this.batch.cull=o??"off",r?.addChild(this)}get items(){return this.batch.items}get cull(){return this.batch.cull}set cull(e){this.batch.cull=e}get size(){return this.batch.items.length}setMatrixAt(e,t){this.batch.setMatrixAt(e,t)}get matrices(){return this.batch.matrices}setInstanceDataAt(e,t,r,o,s,i){this.batch.setInstanceDataAt(e,t,r,o,s,i)}get instanceData(){return this.batch.instanceData}setGeometryAt(e,t){this.batch.setGeometryAt(e,t)}setMaterialAt(e,t){this.batch.setMaterialAt(e,t)}setVisibleAt(e,t){this.batch.setVisibleAt(e,t)}getVisibleAt(e){return this.batch.getVisibleAt(e)}setPassesAt(e,t){this.batch.setPassesAt(e,t)}invalidate(e){this.batch.invalidate(e)}unload(){if(this.destroyed)return;super.unload();let e=new Set,t=this.batch.items;for(let r=0;r<t.length;r++){let o=t[r].geometry;o&&(e.has(o)||(e.add(o),o.unload()),this.batch.invalidate(r))}this.batch.unload()}destroy(e){if(this.destroyed)return;super.destroy(e);let t=qe(e,"geometry"),r=qe(e,"material");if(t||r){let o=new Set,s=new Set;for(let i of this.batch.items)t&&i.geometry&&!o.has(i.geometry)&&(o.add(i.geometry),i.geometry.destroy(!0)),r&&i.material&&!s.has(i.material)&&(s.add(i.material),i.material.destroy(e))}this.batch.destroy()}};var Br=class Ze extends W{static defaultOptions={mode:"perspective",fov:60,zoom:1,near:.1,far:1e3,orthographicSize:5,clippingPlane:null,renderTexture:null};projection=new Y;view=new Y;viewProjection=new Y;frustum=new Ms;cullFrustum=this.frustum;mode;fov=0;zoom=0;near=0;far=0;orthographicSize=0;clippingPlane;renderTexture;_cameraData=null;viewport=new lt(0,0,1,1);jitter=new $t;_lookAtForwardIsPositiveZ=!1;constructor(t={}){let{mode:r,fov:o,zoom:s,near:i,far:n,orthographicSize:a,clippingPlane:c,renderTexture:l,...u}={...Ze.defaultOptions,...$(t)};super({label:"Camera3D",...u}),this.mode=r,this.fov=o,this.zoom=s,this.near=i,this.far=n,this.orthographicSize=a,this.clippingPlane=c??null,this.renderTexture=l??null}usePerspective(t=Ze.defaultOptions.fov,r=Ze.defaultOptions.near,o=Ze.defaultOptions.far){this.mode="perspective",this.fov=t,this.near=r,this.far=o}useOrthographic(t=Ze.defaultOptions.orthographicSize,r=Ze.defaultOptions.near,o=Ze.defaultOptions.far){this.mode="orthographic",this.orthographicSize=t,this.near=r,this.far=o}resetHistory(){this._cameraData&&(this._cameraData._hasHistory=!1)}destroy(t){this.destroyed||(this._cameraData?.destroy(),this._cameraData=null,super.destroy(t))}computeProjection(t,r){if(this.mode==="perspective")r.makePerspective(2*Math.atan(this._tanHalfFovY()),t,this.near,this.far);else{let o=this.orthographicSize/this.zoom;r.makeOrthographic(-o,o,o/t,-o/t,this.near,this.far)}return r}_tanHalfFovY(){return Math.tan(this.fov*Wt/2)/this.zoom}};var Ee=class extends W{get color(){return this._color}set color(e){this._color.setValue(e)}intensity=0;castShadow=!1;get canCastShadow(){return this.castShadow}shadow;_lookAtForwardIsPositiveZ=!1;_color;_gpuShadowData=null;_shadowDataIndex=-1;_shadowRefreshRequested=!0;_autoShadowBounds=null;_autoShadowBoundsFrozen=!1;constructor(e){let{color:t,intensity:r,castShadow:o,shadow:s,...i}=e;super(i),this._color=new oe(t),this.intensity=r??1,this.castShadow=o??!1,this.shadow={bounds:void 0,cascades:void 0,update:1,maxDistance:void 0,lambda:.5,bias:void 0,normalBias:void 0},s&&(s.bounds!==void 0&&(this.shadow.bounds=s.bounds),s.cascades!==void 0&&(this.shadow.cascades=s.cascades),s.update!==void 0&&(this.shadow.update=s.update),s.maxDistance!==void 0&&(this.shadow.maxDistance=s.maxDistance),s.lambda!==void 0&&(this.shadow.lambda=s.lambda),s.bias!==void 0&&(this.shadow.bias=s.bias),s.normalBias!==void 0&&(this.shadow.normalBias=s.normalBias))}refreshShadows(){this._shadowRefreshRequested=!0}fitShadowBounds(){this._autoShadowBoundsFrozen=!1,this._shadowRefreshRequested=!0}_releaseShadowState(){this._gpuShadowData&&(Rs(this._gpuShadowData),this._gpuShadowData=null)}destroy(e){this.destroyed||(this._releaseShadowState(),this._shadowDataIndex=-1,this._shadowRefreshRequested=!1,this._autoShadowBounds=null,this._autoShadowBoundsFrozen=!1,super.destroy(e))}};var ct=class Ka extends Ee{static defaultOptions={color:16777215,intensity:1,castShadow:!1};type="directional";constructor(t={}){super({label:"DirectionalLight",...Ka.defaultOptions,...$(t)})}};var bt=class Wa extends Ee{static defaultOptions={color:16777215,intensity:1,range:0,radius:.1};type="point";range=0;radius=.1;constructor(t={}){let{range:r,radius:o,...s}={...Wa.defaultOptions,...$(t)};super({label:"PointLight",...s}),this.range=r,this.radius=o,this.castShadow&&j("PointLight does not cast shadows; `castShadow` has no effect.")}get canCastShadow(){return!1}};var $a=class ja extends Ee{static defaultOptions={color:16777215,intensity:1,castShadow:!1,range:0,radius:.1,coneAngle:60,penumbra:0};type="spot";range=0;radius=.1;coneAngle=0;penumbra=0;constructor(t={}){let{range:r,radius:o,coneAngle:s,penumbra:i,...n}={...ja.defaultOptions,...$(t)};super({label:"SpotLight",...n}),this.range=r,this.radius=o,this.coneAngle=s,this.penumbra=i}};var go=new Y,Ya=0,Xa=class Qa{static defaultOptions={};nodeCount=0;jointCount=0;parent;joints;inverseBindMatrices;localPosition;localRotation;localScale;worldMatrix;dirty=!0;_bonePitIndex=-1;_bonePitTick=-1;_worldId=++Ya;_destroyed=!1;_labelToIndex;_bindShapeInverse;_nodeWorldMatrix;_containerBones=[];constructor(t){t={...Qa.defaultOptions,...$(t)};let{parent:r,joints:o,inverseBindMatrices:s,labels:i,bindShapeMatrix:n}=t;this.nodeCount=r.length,this.jointCount=o.length,this.parent=r,this.joints=o,this.inverseBindMatrices=s,this.localPosition=new Float32Array(this.nodeCount*3),this.localRotation=new Float32Array(this.nodeCount*4),this.localScale=new Float32Array(this.nodeCount*3),this._nodeWorldMatrix=new Float32Array(this.nodeCount*16),this.worldMatrix=new Float32Array(this.jointCount*12);for(let a=0;a<this.nodeCount;a++){this.localRotation[a*4+3]=1,this.localScale[a*3+0]=1,this.localScale[a*3+1]=1,this.localScale[a*3+2]=1;let c=a*16;this._nodeWorldMatrix[c+0]=1,this._nodeWorldMatrix[c+5]=1,this._nodeWorldMatrix[c+10]=1,this._nodeWorldMatrix[c+15]=1}if(i){this._labelToIndex=Object.create(null);for(let a=0;a<i.length;a++)this._labelToIndex[i[a]]=a}n&&(go.fromArray(n).getInverse(go,!0),this._bindShapeInverse=new Float32Array(go.elements))}indexOf(t){let r=this._labelToIndex[t];if(r===void 0)throw new Error(`Unknown bone label: ${t}`);return r}setLocalTRS(t,r,o,s,i,n,a,c,l=1,u=1,h=1){let d=t*3;this.localPosition[d+0]=r,this.localPosition[d+1]=o,this.localPosition[d+2]=s;let m=t*4;this.localRotation[m+0]=i,this.localRotation[m+1]=n,this.localRotation[m+2]=a,this.localRotation[m+3]=c;let f=t*3;this.localScale[f+0]=l,this.localScale[f+1]=u,this.localScale[f+2]=h,this.dirty=!0}updateWorld(){if(this._containerBones.length!==0&&this._syncContainerBones(),!!this.dirty){for(let t=0;t<this.nodeCount;t++){let r=this.parent[t];this._writeTRSToMat4(t,this._nodeWorldMatrix),r>=0?Y.multiplyAffine(this._nodeWorldMatrix,t*16,this._nodeWorldMatrix,r*16,this._nodeWorldMatrix,t*16):this._bindShapeInverse!==void 0&&Y.multiplyAffine(this._nodeWorldMatrix,t*16,this._bindShapeInverse,0,this._nodeWorldMatrix,t*16)}for(let t=0;t<this.jointCount;t++){let r=this.joints[t];Y.multiplyAffineTo3x4(this.worldMatrix,t*12,this._nodeWorldMatrix,r*16,this.inverseBindMatrices,t*16)}this._worldId=++Ya,this.dirty=!1}}bindContainerBone(t,r){this._containerBones.push({boneIndex:t,src:r})}_syncContainerBones(){let t=this._containerBones;for(let r=0;r<t.length;r++){let{boneIndex:o,src:s}=t[r];s._localTransformDirty&&(s.updateLocalTransform(),s._localTransformDirty=!1);let i=s.localTransform.elements,n=s.quaternion,a=s.scale,c=o*3,l=o*4,u=this.localPosition,h=this.localRotation,d=this.localScale;(u[c]!==i[12]||u[c+1]!==i[13]||u[c+2]!==i[14]||h[l]!==Math.fround(n.x)||h[l+1]!==Math.fround(n.y)||h[l+2]!==Math.fround(n.z)||h[l+3]!==Math.fround(n.w)||d[c]!==Math.fround(a.x)||d[c+1]!==Math.fround(a.y)||d[c+2]!==Math.fround(a.z))&&(u[c]=i[12],u[c+1]=i[13],u[c+2]=i[14],h[l]=n.x,h[l+1]=n.y,h[l+2]=n.z,h[l+3]=n.w,d[c]=a.x,d[c+1]=a.y,d[c+2]=a.z,this.dirty=!0)}}destroy(){this._destroyed||(this._destroyed=!0,this._containerBones.length=0,this._bonePitIndex=-1,this._bonePitTick=-1)}_writeTRSToMat4(t,r){let o=t*3,s=t*4,i=t*3,n=t*16,a=this.localPosition[o+0],c=this.localPosition[o+1],l=this.localPosition[o+2],u=this.localRotation[s+0],h=this.localRotation[s+1],d=this.localRotation[s+2],m=this.localRotation[s+3],f=this.localScale[i+0],p=this.localScale[i+1],g=this.localScale[i+2],_=u+u,w=h+h,v=d+d,x=u*_,b=u*w,T=u*v,P=h*w,I=h*v,y=d*v,C=m*_,S=m*w,D=m*v;r[n+0]=(1-(P+y))*f,r[n+1]=(b+D)*f,r[n+2]=(T-S)*f,r[n+3]=0,r[n+4]=(b-D)*p,r[n+5]=(1-(x+y))*p,r[n+6]=(I+C)*p,r[n+7]=0,r[n+8]=(T+S)*g,r[n+9]=(I-C)*g,r[n+10]=(1-(x+P))*g,r[n+11]=0,r[n+12]=a,r[n+13]=c,r[n+14]=l,r[n+15]=1}};var Wl=new Y,Za=new H,Ja=new He,ec=new H;function rc(e,t){if(e instanceof ue)t.add(e.material);else if(e instanceof kt){let o=e.batch.items;for(let s=0;s<o.length;s++)o[s].material&&t.add(o[s].material)}let r=e.children;for(let o=0;o<r.length;o++){let s=r[o];s instanceof xo||rc(s,t)}}function tc(e,t){if(typeof t=="function"){let o=new Map;return e.map(s=>{let i=o.get(s);return i||o.set(s,i=t(s)),i})}if(Array.isArray(t))return e.map((o,s)=>t[s]??o);let r=t;return e.map(o=>o.label!==void 0&&r[o.label]||o)}var xo=class _o extends W{static defaultOptions={castShadow:!0,receiveShadow:!0,autoUpdate:!0,autoPlay:!1};source;player;skeletons=[];cameras=[];_builtMeshes=[];_materials;constructor(t){t instanceof fr&&(t={source:t});let{source:r,scene:o,castShadow:s,receiveShadow:i,autoUpdate:n,autoPlay:a,hitVolume:c,width:l,height:u,depth:h,parent:d,materials:m,...f}={..._o.defaultOptions,...$(t)};super({label:"Model3D",...f}),this.source=r,m&&(this._materials=tc(r.materials,m));let p=r._descriptor,g=this.skeletons,_={nodeMap:{},detachedSkinnedNodes:new Map,castShadow:s,receiveShadow:i},{nodeMap:w,detachedSkinnedNodes:v}=_;if(p.skins&&p.skins.forEach(x=>{let b=new Xa({parent:x.skeletonParent,joints:x.skeletonJoints,inverseBindMatrices:x.inverseBindMatrices,labels:x.skeletonLabels,bindShapeMatrix:x.bindShapeMatrix});if(g.push(b),!!x.skeletonNodes)for(let T=0;T<x.skeletonNodes.length;T++){let P=x.skeletonNodes[T],I=p.nodes?.[P];if(I){let y=I.position,C=I.rotation,S=I.scale;b.setLocalTRS(T,y?.[0]??0,y?.[1]??0,y?.[2]??0,C?.[0]??0,C?.[1]??0,C?.[2]??0,C?.[3]??1,S?.[0]??1,S?.[1]??1,S?.[2]??1)}w[P]={skeleton:b,boneIndex:T}}}),p.scenes&&p.scenes.length>0){let x=p.scenes[p.defaultScene??0];o&&(x=r.scene[o]||x),x.children&&x.children.forEach(b=>{let T=this._createNode(b,_);T.length&&this.addChild(...T)})}else if(p.nodes&&p.nodes.length>0){let x=this._createNode(0,_);x.length&&this.addChild(...x)}for(let[x,b]of v){let T=w[b];(T instanceof W?T:this).addChild(w[x])}if(p.skins)for(let x=0;x<p.skins.length;x++){let b=g[x],T=p.skins[x].skeletonNodes;if(T)for(let P=0;P<T.length;P++){let I=T[P];if(v.has(I))continue;let y=w[I];y instanceof W&&b.bindContainerBone(P,y)}}Object.keys(r.animations).length&&(this.player=new _i({target:this,animations:r.animations,nodeMap:w,autoUpdate:n,autoPlay:a})),c!==void 0&&(this.hitVolume=c),l!==void 0&&(this.width=l),u!==void 0&&(this.height=u),h!==void 0&&(this.depth=h),d?.addChild(this)}_createMesh(t,r){let o=this.source.geometries[t.geometry];if(!o)return new W;let s=t.materials||[],i=t.skin!==void 0?this.skeletons[t.skin]:void 0,n=o[0]?.morphTargetCount??0,a;n>0&&(a=new Float32Array(n),t.weights&&t.weights.length===n&&a.set(t.weights));let c=(u,h)=>{let d=s[h],m=new ue({geometry:u,material:this.materials[d],skeleton:i,castShadow:r.castShadow,receiveShadow:r.receiveShadow,weights:a});return this._builtMeshes.push({mesh:m,index:d}),m};if(o.length===1)return c(o[0],0);let l=new W;return o.forEach((u,h)=>l.addChild(c(u,h))),a&&(l.weights=a),l}_createLight(t){let r=this.source._descriptor.lights?.[t.light];if(!r)return new W;let{type:o,color:s,intensity:i,range:n,coneAngle:a,penumbra:c}=r;return o===0?new ct({color:s,intensity:i}):o===1?new bt({color:s,intensity:i,range:n}):o===2?new $a({color:s,intensity:i,range:n,coneAngle:a,penumbra:c}):new W}_createCamera(t){let r=this.source._descriptor.cameras?.[t.camera];if(!r)return new W;let{mode:o,fov:s,near:i,far:n,orthographicSize:a}=r,c=new Br({mode:o===1?"orthographic":"perspective",fov:s,near:i,far:n,orthographicSize:a});return this.cameras.push(c),c}_createNode(t,r){let o=this.source._descriptor,s=o.nodes?.[t];if(!s)return[];let i=s.children?.flatMap(l=>this._createNode(l,r))??[];if(s.isJoint)return i;let n;s.geometry!==void 0?n=this._createMesh(s,r):s.light!==void 0?n=this._createLight(s):s.camera!==void 0?n=this._createCamera(s):n=new W;let a=s.skin!==void 0?o.skins?.[s.skin]:void 0,c=a!==void 0&&s.geometry!==void 0;return c?a.bindShapeMatrix&&(Wl.fromArray(a.bindShapeMatrix).decompose(Za,Ja,ec),n.position.copyFrom(Za),n.quaternion.copyFrom(Ja),n.scale.copyFrom(ec)):(s.position&&n.position.fromArray(s.position),s.scale&&n.scale.fromArray(s.scale),s.rotation&&n.quaternion.fromArray(s.rotation)),s.label&&(n.label=s.label),s.visible===!1&&(n.visible=!1),i.length&&n.addChild(...i),r.nodeMap[t]=n,c?(r.detachedSkinnedNodes.set(t,a.parentNode??-1),[]):[n]}get materials(){return this._materials??this.source.materials}set materials(t){this._materials=t&&tc(this.source.materials,t);let r=this.materials;for(let{mesh:o,index:s}of this._builtMeshes){let i=o.parent;for(;i&&i!==this;)i=i.parent;i&&(o.material=r[s])}}static from(t,r){return new _o({...r,source:t})}unload(){super.unload();let t=new Set;rc(this,t);for(let r of t)r.unload()}destroy(t){if(!this.destroyed){this.player?.destroy(),this.player=void 0;for(let r of this.skeletons)r.destroy();this.skeletons=null,this.cameras=null,this._builtMeshes=null,this._materials=void 0,super.destroy(t)}}};function oc(e,t){let r=t.passes?.filter(y=>y.enabled)??[],o=r.filter(y=>y.stage==="beforeOpaque"),s=r.filter(y=>y.stage==="afterOpaque"),i=r.filter(y=>y.stage==="afterTransparent"),n=r.filter(y=>y.stage==="beforeToneMapping"),a=r.filter(y=>y.stage==="afterToneMapping");$l(e,n,a);let c=n.length>0,l=t.toneMapping,u=c&&l!=="custom"?l:void 0,h=ns(t.passes??[],t.sceneOutputs),d=n.length+a.length,m=(t.composite??!1)||d>0||h.length>0,f=u||m&&d===0?["outputPass"]:[],p=[...n,...f,...a],g=p[0],_=g instanceof Et&&g.inputMips,w=e.view.antialias&&h.every(y=>la(e,y.format)),v=new Gn({globalTextureBindings:t.globalTextureBindings,defaultColor:y=>y.defaultTarget.colorTexture,defaultDepth:y=>y.defaultTarget.depthStencilTexture,sceneColor:m?{antialias:w,autoGenerateMipmaps:_,format:c?"rgba16float":void 0,label:"sceneColor"}:void 0,sceneDepth:m?{antialias:w,label:"sceneDepth"}:void 0,sceneOutputs:h}),x=v.createColor({autoGenerateMipmaps:!0,label:"opaqueColorCopy"}),b=v.createDepth({label:"opaqueDepthCopy"}),T={renderer:e,opaqueColor:x,opaqueDepth:b},P=jl(v,e);for(let y of o)y.build(v,T);v.addPass(new Zn({renderer:e,attachedOutputs:h})),v.addPass(new jn({renderer:e,attachedOutputs:h})),v.addPass(new Jn({renderer:e,attachedOutputs:h}));for(let y of s)y.build(v,T);v.addPass(new Xn({renderer:e,opaqueDepthHandle:b})),v.addPass(new Qn({renderer:e,opaqueColorHandle:x})),v.addPass(new ea({renderer:e,opaqueColorHandle:x,attachedOutputs:h})),v.addPass(new Yn({renderer:e,opaqueColorHandle:x,opaqueDepthHandle:b})),v.addPass(new ta({renderer:e,attachedOutputs:h}));for(let y of i)y.build(v,T);let I=v.sceneColor;for(let y=0;y<p.length;y++){let C=p[y],S=p[y+1],D=S===void 0?null:v.createColor({autoGenerateMipmaps:S!=="outputPass"&&S.inputMips,format:u&&y>=n.length?"rgba8unorm":void 0,label:"effectChain"});C==="outputPass"?v.addPass(new za({renderer:e,source:I,toneMapping:u,writes:D})):C.build(v,{...T,input:I,output:D}),D&&(I=D)}return v.compile(),{graph:v,handles:{opaqueColor:x,opaqueDepth:b,shadowMap:P}}}function $l(e,t,r){for(let o of[...t,...r])if(!(o instanceof Et))throw new Error(`${o.constructor.name}: the '${o.stage}' stage is reserved for PostEffect subclasses (extend PostEffect, or use a scene stage).`);t.length>0&&ws(e,`View3D, for the float scene that ${t[0].constructor.name} reads`)}function jl(e,t){let r,o=e.importDepth(()=>r.renderTarget.depthStencilTexture);return r=t.renderPipes.view3d.createShadowPass({shadowMapHandle:o}),e.addPass(r),o}var Yl=new te,Xl=new re;function yo(e,t,r){let{center:o,radius:s}=Xl.setFromBox(t.getLocalBounds(Yl)),i=s>0?s:1,n=e._tanHalfFovY(),a=Math.atan(n),c=Math.atan(n*r),l=i/Math.sin(Math.min(c,a));e.near=l/100,e.far=l*100,e.position.set(o.x,o.y,o.z+l)}var sc=class{items=[];count=0;_freeList=new Uint32Array(1024);_freeCount=0;_uidToIndex=new Map;add(e){let t;this._freeCount>0?t=this._freeList[--this._freeCount]:t=this.count++,this.items[t]=e,this._uidToIndex.set(e.uid,t)}remove(e){let t=this._uidToIndex.get(e.uid);if(t!==void 0){if(this.items[t]=null,this._uidToIndex.delete(e.uid),this._freeCount>=this._freeList.length){let r=new Uint32Array(this._freeList.length*2);r.set(this._freeList),this._freeList=r}this._freeList[this._freeCount++]=t}}getIndex(e){return this._uidToIndex.get(e.uid)??-1}};var Ql={linear:na,exponential:ia,exp2:sa},Zl=-1,ic=new jt,vt=new $t,wt=new Y,ke=new Y,Ce=new H,Jl=new nt,Ot=class bo extends Yo{static defaultOptions={width:256,height:256,anchor:0,shadowQuality:"medium",shadowFilter:"pcf",toneMapping:"none",exposure:1,autoResize:!1};allowChildren=!1;renderPipeId="view3d";batched=!1;root;events;_camera;_anchor=new zo({_onUpdate:()=>this.onViewUpdate()});_width=0;_height=0;autoResize;_frameOnResize=!1;_userOnRender=null;_onRender=t=>{this.autoResize&&this._resize(t.screen.width,t.screen.height),this._userOnRender?.(t)};get onRender(){return this._userOnRender}set onRender(t){this._userOnRender=t??null}lights=[];shadowQuality;_shadowFilter="pcf";exposure=1;_background=null;_toneMapping="none";_toneMappingBit=sr.none;_fog=null;_fogBit=null;_environment=null;_envBit=io;_meshSlots=new sc;meshes=new mt("_allMeshIndex");_skinnedMeshes=new mt("_skinnedMeshIndex");_morphedMeshes=new mt("_morphedMeshIndex");_sceneBatch=new Cr({items:this._meshSlots.items});_meshBatches=[this._sceneBatch];_meshBatchesDirtyId=0;passByBit=Object.create(null);_dirtyHookBits=0;_graph;_passesInitialized=!1;_graphGlobalData=null;_buildGraph;_composite;_compositeRequested=!1;_passes=[];_passesEnabledKey=0;_lightDataList=new En;_shadowDataList=new ca;_hasShadows=!1;_bonePit=new Mn;_lastBonePitBufferVersion=0;_lastAtlasBufferVersion=0;_childrenToUpdate=Object.create(null);_renderablesToUpdate={list:[],index:0};_updateTick=0;constructor(t={}){super({});let{root:r,camera:o,width:s,height:i,anchor:n,shadowQuality:a,shadowFilter:c,environment:l,background:u,toneMapping:h,exposure:d,fog:m,cull:f,composite:p,resolution:g,graph:_,passes:w,parent:v,autoResize:x,...b}={...bo.defaultOptions,...$(t)};this.events=new wa(this),this.shadowQuality=a,this._shadowFilter=c,this.environment=l??null,this.background=u??null,this._toneMapping=h,this.exposure=d,this._composite=p??!1,this.resolution=g??"inherit",this._buildGraph=_,w&&(this._passes=w.slice()),m&&(this.fog=m),this.anchor=n,this._width=s,this._height=i,this.autoResize=x,this.root=r??new W,this._attach(this.root),this._sceneBatch.cull=f??"gpu",this.camera=o??new Br,Object.assign(this,b),v?.addChild(this)}static from(t,r={}){let{scene:o,castShadow:s,receiveShadow:i,autoUpdate:n,autoPlay:a,materials:c,light:l,...u}=r,h=new xo({source:t,scene:o,castShadow:s,receiveShadow:i,autoUpdate:n,autoPlay:a,materials:c}),d=u.camera??h.cameras[0],m=new bo({...u,root:h,camera:d});return d||(m.autoResize?m._frameOnResize=!0:yo(m.camera,h,m.width/m.height)),l!==!1&&!m.lights.length&&m.camera.addChild(new ct),m}get camera(){return this._camera}set camera(t){if(this._camera!==t&&(this._camera=t,t._view3d!==this)){if(t.parent!==null)throw new Error("Camera3D is parented under a Container3D that isn't in this View3D's scene graph. Add the camera (or its ancestor) to view3d.root first.");this.root.addChild(t)}}get anchor(){return this._anchor}set anchor(t){typeof t=="number"?this._anchor.set(t):this._anchor.copyFrom(t)}get width(){return this._width}set width(t){this.setSize(t,this._height)}get height(){return this._height}set height(t){this.setSize(this._width,t)}setSize(t,r){this.autoResize=!1,typeof t=="object"&&(r=t.height??t.width,t=t.width),this._resize(t,r??t)}_resize(t,r){t===this._width&&r===this._height||(this._width=t,this._height=r,this.onViewUpdate(),this._frameOnResize&&(this._frameOnResize=!1,yo(this._camera,this.root,t/r)))}getSize(t){return t||={},t.width=this._width,t.height=this._height,t}worldToScreen(t,r,o=!1){let s=this._camera;if(s.getGlobalTransform(ke,o),ke.getInverse(ke),Ce.copyFrom(t).applyAffineMatrix4(ke),s.mode==="perspective"&&Ce.z>=0)return null;let i=this._width,n=this._height,{x:a,y:c,width:l,height:u}=s.viewport,h=l*i,d=u*n;return!(h>0)||!(d>0)?(Pe("View3D.worldToScreen:degenerate","View3D.worldToScreen: view size or camera viewport has zero area."),null):(s.computeProjection(h/d,wt),Ce.applyMatrix4(wt),vt.x=(a-this._anchor.x)*i+(Ce.x*.5+.5)*h,vt.y=(c-this._anchor.y)*n+(.5-Ce.y*.5)*d,this.getGlobalTransform(ic,o).apply(vt,r))}screenToRay(t,r=new nt,o=!1){let s=this._camera,i=this._width,n=this._height,{x:a,y:c,width:l,height:u}=s.viewport,h=l*i,d=u*n;if(!(h>0)||!(d>0))return Pe("View3D.screenToRay:degenerate","View3D.screenToRay: view size or camera viewport has zero area."),r.origin.set(0),r.direction.set(0),r;this.getGlobalTransform(ic,o).applyInverse(t,vt);let m=(vt.x-(a-this._anchor.x)*i)/h*2-1,f=1-(vt.y-(c-this._anchor.y)*n)/d*2;return s.computeProjection(h/d,wt),wt.getInverse(wt),Ce.set(m,f,Zl).applyMatrix4(wt),s.getGlobalTransform(ke,o),s.mode==="perspective"?(ke.extractPosition(r.origin),Ce.applyAffineMatrix4(ke),r.direction.copyFrom(Ce).subtract(r.origin).normalize()):(Ce.z=0,Ce.applyAffineMatrix4(ke,r.origin),r.direction.set(0,0,-1).transformDirection(ke)),r}screenToWorld(t,r,o,s=!1){let i=this.screenToRay(t,Jl,s);return typeof r=="number"?i.at(r,o):i.intersectPlane(r,o)}get toneMapping(){return this._toneMapping}set toneMapping(t){if(this._toneMapping!==t){if(this._toneMapping=t,this._passesInitialized&&this._graph.sceneIsLinear){this._teardownGraph();return}this._toneMappingBit=sr[t],this._invalidateMaterialShaders()}}get cull(){return this._sceneBatch.cull}set cull(t){this._sceneBatch.cull=t}resolution;get shadowFilter(){return this._shadowFilter}set shadowFilter(t){this._shadowFilter!==t&&(this._shadowFilter=t,this._invalidateMaterialShaders())}get fog(){return this._fog}set fog(t){if(this._fog===t)return;this._fog=t;let r=t?Ql[t.type??"linear"]:null;r!==this._fogBit&&(this._fogBit=r,this._invalidateMaterialShaders())}get passes(){return this._passes}set passes(t){this._passes=t?t.slice():[],this._passesInitialized&&this._teardownGraph()}_computePassesKey(){let t=0;for(let r=0;r<this._passes.length;r++)this._passes[r].enabled&&(t|=1<<(r&31));return t}_teardownGraph(){this._graph.unload();for(let t=0;t<this.lights.length;t++)this.lights[t].refreshShadows();this._graph.destroy(),this._passesInitialized=!1,this._graphGlobalData=null,this._invalidateMaterialShaders()}get environment(){return this._environment}set environment(t){if(this._environment===t)return;this._environment=t;let r=t===null?io:t instanceof _e?ra:oa;r!==this._envBit&&(this._envBit=r,this._invalidateMaterialShaders())}get background(){return this._background}set background(t){this._background=t===null||t instanceof _e||typeof t=="object"&&"skyColor"in t?t:oe.shared.setValue(t).toNumber()}_syncShadowSampling(){if(this._hasShadows)return;let t=this.lights,r=0;for(let o=0;o<t.length;o++){let s=t[o];if(!(!s._worldVisible||s.type==="ambient")){if(r>=32)return;if(r++,!!s.canCastShadow){this._hasShadows=!0,this._invalidateMaterialShaders();return}}}}_invalidateMaterialShaders(){let t=this.meshes.items;for(let r=0;r<t.length;r++)t[r]._markBatchDirty();for(let r=1;r<this._meshBatches.length;r++){let o=this._meshBatches[r],s=o.items;for(let i=0;i<s.length;i++)s[i]._batchDirty=!0;if(o._dirtyIndices){for(let i=0;i<s.length;i++)o._dirtyIndices[i]=i;o._dirtyCount=s.length}}}_onRenderableUpdate(t){let r=this._renderablesToUpdate;r.list[r.index++]=t}updateBounds(){let t=this._bounds,r=this._width,o=this._height,{x:s,y:i}=this._anchor;t.minX=-s*r,t.maxX=t.minX+r,t.minY=-i*o,t.maxY=t.minY+o}_attach(t,r=xt(t)){t._updateTick=-1,t._view3d=this,t===this.root?t._relativeSceneDepth=0:t._relativeSceneDepth=t.parent._relativeSceneDepth+1,t.didChange=!0,this._onChildUpdate(t);let o=t._eventMode,s=o==="none"||!t._interactiveChildren||r===0?0:o==="static"||o==="dynamic"?2:r,i=t.children;for(let n=0;n<i.length;n++)this._attach(i[n],s);t instanceof kt?(this._meshBatches.push(t.batch),this._meshBatchesDirtyId++):t instanceof ue?(this._meshSlots.add(t),this.meshes.add(t),t.skeleton&&this._skinnedMeshes.add(t),t._morph&&this._morphedMeshes.add(t),t.geometry._meshes.add(t),t.material._meshes.add(t),t._markBatchDirty()):t instanceof Ee&&this.lights.push(t),r!==0&&(t._isPickCandidate()||r===2&&o!=="none"&&t._hasPickVolume())&&this.events._addInteractive(t),t._hitVolumeInput!==null&&this.events._clipVolumeCount++}_detach(t){let r=t.children;for(let o=0;o<r.length;o++)this._detach(r[o]);if(t instanceof kt){let o=this._meshBatches.indexOf(t.batch);o>0&&(this._meshBatches.splice(o,1),this._meshBatchesDirtyId++)}else if(t instanceof ue){let o=this._meshSlots.getIndex(t);this._sceneBatch.setPassesAt(o,0),this._meshSlots.remove(t),this.meshes.remove(t),this._sceneBatch.storeBuffer.remove(t),t.geometry._meshes.remove(t),t.material._meshes.remove(t),t.didRenderableUpdate=!1,t._lastWorldVisible=1,t._lastBonePitIndex=-1,t.skeleton&&this._skinnedMeshes.remove(t),t._morph&&(this._morphedMeshes.remove(t),t._morph._store?.freeSlot(t._morph))}else if(t instanceof Ee){let o=this.lights.indexOf(t);o>-1&&this.lights.splice(o,1),t._releaseShadowState()}t._pickIndex!==-1?this.events._removeInteractive(t):this.events._clearPickState(t),t._hitVolumeInput!==null&&this.events._clipVolumeCount--,t._view3d=null}_onChildUpdate(t){let r=this._childrenToUpdate[t._relativeSceneDepth];r||(r=this._childrenToUpdate[t._relativeSceneDepth]={index:0,list:[]}),r.list[r.index++]=t}_invalidateDrawCaches(){for(let t=0;t<this._meshBatches.length;t++)this._meshBatches[t].invalidateDrawCaches()}_invalidateBundleCaches(){for(let t=0;t<this._meshBatches.length;t++)this._meshBatches[t].invalidateBundleCaches()}_releasePooledTextures(){this._passesInitialized&&(this._graph._releaseTransients(),this._invalidateBundleCaches())}addChild(...t){throw new Error("View3D.addChild() is not available. Use view.root.addChild() instead.")}removeChild(...t){throw new Error("View3D.removeChild() is not available. Use view.root.removeChild() instead.")}removeChildren(t,r){throw new Error("View3D.removeChildren() is not available. Use view.root.removeChildren() instead.")}removeChildAt(t){throw new Error("View3D.removeChildAt() is not available. Use view.root.removeChildAt() instead.")}getChildAt(t){throw new Error("View3D.getChildAt() is not available. Use view.root.getChildAt() instead.")}setChildIndex(t,r){throw new Error("View3D.setChildIndex() is not available. Use view.root.setChildIndex() instead.")}getChildIndex(t){throw new Error("View3D.getChildIndex() is not available. Use view.root.getChildIndex() instead.")}addChildAt(t,r){throw new Error("View3D.addChildAt() is not available. Use view.root.addChildAt() instead.")}swapChildren(t,r){throw new Error("View3D.swapChildren() is not available. Use view.root.swapChildren() instead.")}reparentChild(...t){throw new Error("View3D.reparentChild() is not available. Use view.root.reparentChild() instead.")}reparentChildAt(t,r){throw new Error("View3D.reparentChildAt() is not available. Use view.root.reparentChildAt() instead.")}_ensureInitialized(t,r,o){let s=this.resolution==="inherit"?o:this.resolution,i=this._composite||s!==o;if(this._passesInitialized){let n=this._passes.length>0&&this._passesEnabledKey!==this._computePassesKey(),a=i!==this._compositeRequested&&!(i&&this._graph.sceneColor!==this._graph.defaultColor);(n||a)&&this._teardownGraph()}if(this._passesInitialized){if(this._graphGlobalData!==r)throw new Error("View3D: a view renders with one renderer; its render graph was built for another")}else{this._graphGlobalData=r;let n={composite:i,passes:this._passes,toneMapping:this._toneMapping,globalTextureBindings:r.globalTextureBindings};this._graph=this._buildGraph?this._buildGraph(t,n):oc(t,n).graph,this._graph.compile(),this._toneMappingBit=this._graph.sceneIsLinear?null:sr[this._toneMapping],this._passesEnabledKey=this._computePassesKey(),this._compositeRequested=i;for(let a in this.passByBit)delete this.passByBit[a];this._dirtyHookBits=0;for(let a of this._graph.passes){let c=a;if(c.bit===G.NONE)continue;let l=this.passByBit[c.bit];if(c.camera){if(l)continue}else if(l&&!l.camera)throw new Error(`Render pass "${c.name}" is used twice in this view; give the second one a camera.`);this.passByBit[c.bit]=c,this._dirtyHookBits|=c.bit}for(let a of this._graph.passes){let c=a;if(!(c.bit===G.NONE||!c.descriptor)&&this.passByBit[c.bit]!==c)throw new Error(`Render pass "${c.name}" has a descriptor, but another pass owns that name. Put the descriptor there, or give this pass its own name.`)}this._passesInitialized=!0}this._graph.resolution=this._graph.sceneColor===this._graph.defaultColor?o:s}unload(){if(!this.destroyed){for(let t=0;t<this._meshBatches.length;t++)this._meshBatches[t].unload();for(let t=0;t<this.lights.length;t++){let r=this.lights[t];r._gpuShadowData&&(r._releaseShadowState(),r.refreshShadows())}this._bonePit.unload(),this._passesInitialized&&this._teardownGraph(),super.unload()}}destroy(t){if(this.destroyed)return;this.unload();let r=this.root;r instanceof ue&&!r.destroyed&&(r.geometry._meshes.remove(r),r.material._meshes.remove(r),r.didRenderableUpdate=!1),qe(t,"children")?this.root.destroy(t):(this.root.removeChildren(0,this.root.children.length),this.root._view3d=null),this._passesInitialized&&this._graph&&this._graph.destroy(),this._bonePit.destroy();let o=this._morphedMeshes.items;for(let s=0;s<o.length;s++){let i=o[s]._morph;i._store?.freeSlot(i)}this._sceneBatch.destroy(),this._meshSlots.items.length=0,this._meshSlots.count=0,this.meshes=null,this._skinnedMeshes=null,this._morphedMeshes=null,this._childrenToUpdate=null,this._renderablesToUpdate=null,this.events.destroy(),this.passByBit=null,this._dirtyHookBits=0,super.destroy(t),this.lights=null,this._meshBatches=null}};function nc(){pe.push({type:"mat4x4<f32>",test:e=>e.value.elements?.length===16,uniform:`
        gl.uniformMatrix4fv(ud[name].location, false, uv[name].elements);
        `,ubo:`
        var v = uv[name].elements;
        for(var i=0;i<16;i++)
        {
            data[offset + i] = v[i];
        }
    `}),pe.push({type:"mat3x3<f32>",test:e=>e.value.elements?.length===9,uniform:`
        gl.uniformMatrix3fv(ud[name].location, false, uv[name].elements);
        `,ubo:`
        var v = uv[name].elements;
        data[offset] = v[0];
        data[offset + 1] = v[1];
        data[offset + 2] = v[2];
        data[offset + 4] = v[3];
        data[offset + 5] = v[4];
        data[offset + 6] = v[5];
        data[offset + 8] = v[6];
        data[offset + 9] = v[7];
        data[offset + 10] = v[8];
    `}),pe.push({type:"vec3<f32>",test:e=>e.type==="vec3<f32>"&&e.size===1&&e.value.x!==void 0,uniform:`
        cv = ud[name].value;
        v = uv[name];

        if(cv[0] !== v.x || cv[1] !== v.y || cv[2] !== v.z)
        {
            cv[0] = v.x;
            cv[1] = v.y;
            cv[2] = v.z;
            gl.uniform3f(ud[name].location, v.x, v.y, v.z);
        }
        `,ubo:`
        v = uv[name];
        data[offset] = v.x;
        data[offset + 1] = v.y;
        data[offset + 2] = v.z;
    `}),pe.push({type:"vec3<f32>",test:e=>e.type==="vec3<f32>"&&e.value.r!==void 0&&e.value.g!==void 0&&e.value.b!==void 0,uniform:`
        cv = ud[name].value;
        v = uv[name];

        if(cv[0] !== v.r || cv[1] !== v.g || cv[2] !== v.b)
        {
            cv[0] = v.r;
            cv[1] = v.g;
            cv[2] = v.b;
            gl.uniform3f(ud[name].location, v.r, v.g, v.b);
        }
        `,ubo:`
        v = uv[name];
        data[offset] = v.r;
        data[offset + 1] = v.g;
        data[offset + 2] = v.b;
    `})}ot.add(cn,an,wi,mn);ot.mixin(W,Sa);ot.mixin(Ot,Da);var eh=[{extension:{type:fe.WebGLLoader,name:"pixijs-3d"},load:()=>import("./init-LNCTFTI7.js")},{extension:{type:fe.WebGPULoader,name:"pixijs-3d"},load:()=>import("./init-5PANNQ53.js")}];nc();ot.add(...eh);var vo={name:"toonMaterial",textures:["baseColor"],bindings:{material:{baseColor:"vec4<f32>",bands:"f32",specularSize:"f32",rimPower:"f32",rimIntensity:"f32",alphaCutoff:"f32"}},gpu:{fragment:{material:`
  var baseColor = material.baseColor;

  if (HAS_UVS == 1) {
    var baseTex = sampleBaseColor(input.vUV);
    baseTex = vec4<f32>(baseTex.rgb / max(baseTex.a, 0.001), baseTex.a);
    baseColor *= baseTex;
  }

  albedo *= baseColor.rgb;
  alpha *= baseColor.a;

  var viewDir = normalize(camera.uCameraPosition.xyz - input.vPosition);
  let bands = max(material.bands, 1.0);
  let specularSize = material.specularSize;
  let rimPower = material.rimPower;
  let rimIntensity = material.rimIntensity;
`}},gl:{fragment:{material:`
  vec4 baseColor = material.baseColor;

  if (HAS_UVS == 1) {
    vec4 baseTex = sampleBaseColor(vUV);
    baseTex.rgb /= max(baseTex.a, 0.001);
    baseColor *= baseTex;
  }

  albedo *= baseColor.rgb;
  alpha *= baseColor.a;

  vec3 viewDir = normalize(uCameraPosition.xyz - vPosition);
  float bands = max(material.bands, 1.0);
  float specularSize = material.specularSize;
  float rimPower = material.rimPower;
  float rimIntensity = material.rimIntensity;
`}}},wo=gr({name:"toonLighting",preLighting:{gpu:`
  var diffuseLight = vec3<f32>(0.0);
  var specLight = vec3<f32>(0.0);

  let ambientColor = global.uGlobalLightParams.xyz;
  diffuseLight += ambientColor * 0.4;
`,gl:`
  vec3 diffuseLight = vec3(0.0);
  vec3 specLight = vec3(0.0);

  diffuseLight += uGlobalLightParams.xyz * 0.4;
`},perLight:{gpu:`
    let litAmount = nDotL * attenuation * shadow;

    let quantized = floor(litAmount * bands + 0.5) / bands;
    diffuseLight += light.color * quantized;

    let halfVector = normalize(viewDir + lightDir);
    let nDotH = max(dot(normal, halfVector), 0.0);
    let specStep = smoothstep(1.0 - specularSize - 0.02, 1.0 - specularSize, nDotH);
    specLight += light.color * specStep * shadow * step(0.01, litAmount);
`,gl:`
    float litAmount = nDotL * attenuation * shadow;

    float quantized = floor(litAmount * bands + 0.5) / bands;
    diffuseLight += light.color * quantized;

    vec3 halfVector = normalize(viewDir + lightDir);
    float nDotH = max(dot(normal, halfVector), 0.0);
    float specStep = smoothstep(1.0 - specularSize - 0.02, 1.0 - specularSize, nDotH);
    specLight += light.color * specStep * shadow * step(0.01, litAmount);
`},postLighting:{gpu:`
  let nDotV = max(dot(normal, viewDir), 0.0);
  let rimFactor = pow(1.0 - nDotV, rimPower) * rimIntensity;

  finalColor = albedo * diffuseLight + specLight * 0.5 + vec3<f32>(rimFactor);
`,gl:`
  float nDotV = max(dot(normal, viewDir), 0.0);
  float rimFactor = pow(1.0 - nDotV, rimPower) * rimIntensity;

  finalColor = albedo * diffuseLight + specLight * 0.5 + vec3(rimFactor);
`}});var To=class ac extends Ie{static defaultOptions={bands:3,specularSize:.15,rimPower:3,rimIntensity:.4,outline:!0};constructor(t={}){let{bands:r,specularSize:o,rimPower:s,rimIntensity:i,outline:n,...a}={...ac.defaultOptions,...$(t)},c=[vo,wo],l=[vo,wo];a.alphaMode==="mask"&&(c.push($e),l.push($e)),super({...a,descriptor:{bitsGpu:c,bitsGl:l},passes:{outline:n,...a.passes}}),this.data.bands=r,this.data.specularSize=o,this.data.rimPower=s,this.data.rimIntensity=i}_toOptions(){let t=super._toOptions(),{outline:r,...o}=t.passes??{},{bands:s,specularSize:i,rimPower:n,rimIntensity:a}=this.data;return{...t,passes:o,outline:!!r,bands:s,specularSize:i,rimPower:n,rimIntensity:a}}};var th={gpu:`
fn effect(uv: vec2<f32>) -> vec4<f32> {
  let t = inputTexel();
  let c = 0.25 * (sampleColor(uv + vec2<f32>(-t.x, -t.y)) + sampleColor(uv + vec2<f32>(t.x, -t.y))
    + sampleColor(uv + vec2<f32>(-t.x, t.y)) + sampleColor(uv + vec2<f32>(t.x, t.y)));
  let threshold = fx.uBloom.x;
  let knee = fx.uBloom.y;
  let brightness = max(c.r, max(c.g, c.b));
  var soft = clamp(brightness - threshold + knee, 0.0, 2.0 * knee);
  soft = soft * soft / (4.0 * knee + 0.00001);
  let contribution = max(soft, brightness - threshold) / max(brightness, 0.00001);
  return vec4<f32>(c.rgb * contribution, 1.0);
}
`,gl:`
vec4 effect(vec2 uv) {
  vec2 t = inputTexel();
  vec4 c = 0.25 * (sampleColor(uv + vec2(-t.x, -t.y)) + sampleColor(uv + vec2(t.x, -t.y))
    + sampleColor(uv + vec2(-t.x, t.y)) + sampleColor(uv + vec2(t.x, t.y)));
  float threshold = uBloom.x;
  float knee = uBloom.y;
  float brightness = max(c.r, max(c.g, c.b));
  float soft = clamp(brightness - threshold + knee, 0.0, 2.0 * knee);
  soft = soft * soft / (4.0 * knee + 0.00001);
  float contribution = max(soft, brightness - threshold) / max(brightness, 0.00001);
  return vec4(c.rgb * contribution, 1.0);
}
`},rh={gpu:`
fn effect(uv: vec2<f32>) -> vec4<f32> {
  let t = inputTexel();
  let a = sampleColor(uv + vec2<f32>(-2.0, 2.0) * t).rgb;
  let b = sampleColor(uv + vec2<f32>(0.0, 2.0) * t).rgb;
  let c = sampleColor(uv + vec2<f32>(2.0, 2.0) * t).rgb;
  let d = sampleColor(uv + vec2<f32>(-2.0, 0.0) * t).rgb;
  let e = sampleColor(uv).rgb;
  let f = sampleColor(uv + vec2<f32>(2.0, 0.0) * t).rgb;
  let g = sampleColor(uv + vec2<f32>(-2.0, -2.0) * t).rgb;
  let h = sampleColor(uv + vec2<f32>(0.0, -2.0) * t).rgb;
  let i = sampleColor(uv + vec2<f32>(2.0, -2.0) * t).rgb;
  let j = sampleColor(uv + vec2<f32>(-1.0, 1.0) * t).rgb;
  let k = sampleColor(uv + vec2<f32>(1.0, 1.0) * t).rgb;
  let l = sampleColor(uv + vec2<f32>(-1.0, -1.0) * t).rgb;
  let m = sampleColor(uv + vec2<f32>(1.0, -1.0) * t).rgb;
  let color = e * 0.125 + (a + c + g + i) * 0.03125 + (b + d + f + h) * 0.0625 + (j + k + l + m) * 0.125;
  return vec4<f32>(color, 1.0);
}
`,gl:`
vec4 effect(vec2 uv) {
  vec2 t = inputTexel();
  vec3 a = sampleColor(uv + vec2(-2.0, 2.0) * t).rgb;
  vec3 b = sampleColor(uv + vec2(0.0, 2.0) * t).rgb;
  vec3 c = sampleColor(uv + vec2(2.0, 2.0) * t).rgb;
  vec3 d = sampleColor(uv + vec2(-2.0, 0.0) * t).rgb;
  vec3 e = sampleColor(uv).rgb;
  vec3 f = sampleColor(uv + vec2(2.0, 0.0) * t).rgb;
  vec3 g = sampleColor(uv + vec2(-2.0, -2.0) * t).rgb;
  vec3 h = sampleColor(uv + vec2(0.0, -2.0) * t).rgb;
  vec3 i = sampleColor(uv + vec2(2.0, -2.0) * t).rgb;
  vec3 j = sampleColor(uv + vec2(-1.0, 1.0) * t).rgb;
  vec3 k = sampleColor(uv + vec2(1.0, 1.0) * t).rgb;
  vec3 l = sampleColor(uv + vec2(-1.0, -1.0) * t).rgb;
  vec3 m = sampleColor(uv + vec2(1.0, -1.0) * t).rgb;
  vec3 color = e * 0.125 + (a + c + g + i) * 0.03125 + (b + d + f + h) * 0.0625 + (j + k + l + m) * 0.125;
  return vec4(color, 1.0);
}
`},oh={gpu:`
fn effect(uv: vec2<f32>) -> vec4<f32> {
  let o = 0.5 * inputTexel();
  let tent = 0.25 * (sampleColor(uv + vec2<f32>(-o.x, -o.y)) + sampleColor(uv + vec2<f32>(o.x, -o.y))
    + sampleColor(uv + vec2<f32>(-o.x, o.y)) + sampleColor(uv + vec2<f32>(o.x, o.y)));
  let radius = fx.uBloomUp.x;
  return vec4<f32>(tent.rgb * radius, radius);
}
`,gl:`
vec4 effect(vec2 uv) {
  vec2 o = 0.5 * inputTexel();
  vec4 tent = 0.25 * (sampleColor(uv + vec2(-o.x, -o.y)) + sampleColor(uv + vec2(o.x, -o.y))
    + sampleColor(uv + vec2(-o.x, o.y)) + sampleColor(uv + vec2(o.x, o.y)));
  float radius = uBloomUp.x;
  return vec4(tent.rgb * radius, radius);
}
`},sh={gpu:`
fn effect(uv: vec2<f32>) -> vec4<f32> {
  let base = sampleColor(uv);
  return vec4<f32>(base.rgb + sampleColor2(uv).rgb * fx.uBloomCombine.x, base.a);
}
`,gl:`
vec4 effect(vec2 uv) {
  vec4 base = sampleColor(uv);
  return vec4(base.rgb + sampleColor2(uv).rgb * uBloomCombine.x, base.a);
}
`},Co=class cc extends Et{static defaultOptions={threshold:1,intensity:1,radius:.6,levels:5,resolution:.5};levels=0;resolution=0;_brightUniforms=new ge({uBloom:{value:new Float32Array(4),type:"vec4<f32>"}});_upUniforms=new ge({uBloomUp:{value:new Float32Array(4),type:"vec4<f32>"}});_combineUniforms=new ge({uBloomCombine:{value:new Float32Array(4),type:"vec4<f32>"}});constructor(t={}){let{threshold:r,intensity:o,radius:s,levels:i,resolution:n,...a}={...cc.defaultOptions,...$(t)};super(a),this.levels=Math.max(1,Math.round(i)),this.resolution=n,this.threshold=r,this.intensity=o,this.radius=s}build(t,r){let o=t.sceneIsLinear?Ts(r.renderer):void 0,s=[];for(let i=0;i<this.levels;i++)s.push(t.createColor({resolution:this.resolution/2**i,format:o,label:`bloomLevel${i}`}));t.addPass(new Le({renderer:r.renderer,label:"bloom:bright",fragment:th,uniforms:this._brightUniforms,reads:{color:r.input},writes:s[0]}));for(let i=1;i<this.levels;i++)t.addPass(new Le({renderer:r.renderer,label:`bloom:down${i}`,fragment:rh,reads:{color:s[i-1]},writes:s[i]}));for(let i=this.levels-2;i>=0;i--)t.addPass(new Le({renderer:r.renderer,label:`bloom:up${i}`,fragment:oh,uniforms:this._upUniforms,reads:{color:s[i+1]},writes:s[i],blendMode:"normal"}));t.addPass(new Le({renderer:r.renderer,label:"bloom:combine",fragment:sh,uniforms:this._combineUniforms,reads:{color:r.input,color2:s[0]},writes:r.output}))}get threshold(){return this._brightUniforms.uniforms.uBloom[0]}set threshold(t){this.writeLane(this._brightUniforms,"uBloom",0,t),this.writeLane(this._brightUniforms,"uBloom",1,t*.5)}get intensity(){return this._combineUniforms.uniforms.uBloomCombine[0]}set intensity(t){this.writeLane(this._combineUniforms,"uBloomCombine",0,t)}get radius(){return this._upUniforms.uniforms.uBloomUp[0]}set radius(t){this.writeLane(this._upUniforms,"uBloomUp",0,t)}};var ih={bindGroups:[{name:"global",ubo:!0},"camera"],gpu:`
{{header}}
{{vertexHeader}}

@vertex
fn mainVertex(
  input: VertexInput,
  @builtin(instance_index) ii: u32,
  @builtin(vertex_index) vid: u32
) -> VertexOutput {
  var output: VertexOutput;

  var position: vec4<f32>;
  var normal = input.aNormal;
  var tangent = vec3<f32>(0.0);

  let renderable = uRenderableStorage[uRenderableInstanceStorage[ii].id];
  let batchWorldMatrix = uRenderableStorage[0].transform;
  var modelMatrix = batchWorldMatrix * renderable.transform;

  {{vertexInput}}

  position = vec4<f32>(position.xyz + normalize(normal) * SOLID_EXTRUDE, 1.0);

  let worldPosition = modelMatrix * position;
  output.position = camera.uViewProjectionMatrix * worldPosition;

  {{vertexEnd}}

  return output;
}

@fragment
fn mainFragment(input: FragmentInput) -> @location(0) vec4<f32> {
  return vec4<f32>(SOLID_R, SOLID_G, SOLID_B, 1.0);
}
`,gl:{vertex:`#version 300 es

{{header}}

void main() {
  mat4 modelMatrix;
  vec4 position;
  vec3 normal = aNormal;
  vec3 tangent = vec3(0.0);

  {{input}}

  position.xyz += normalize(normal) * SOLID_EXTRUDE;

  vec4 worldPosition = modelMatrix * position;
  gl_Position = uViewProjectionMatrix * worldPosition;

  {{end}}
}`,fragment:`#version 300 es
out vec4 fragColor;

{{header}}

void main() {
  fragColor = vec4(SOLID_R, SOLID_G, SOLID_B, 1.0);
}`}},lc={name:"solidMesh",attributes:{aNormal:"float32x3"},overrideDefs:{SOLID_EXTRUDE:{type:"f32",default:0},SOLID_R:{type:"f32",default:0},SOLID_G:{type:"f32",default:0},SOLID_B:{type:"f32",default:0}}};function hc(e={}){let t=oe.shared.setValue(e.color??0);return{bitsGpu:[lc],bitsGl:[Us,lc],template:ih,overrides:{SOLID_EXTRUDE:e.extrude??0,SOLID_R:t.red,SOLID_G:t.green,SOLID_B:t.blue}}}var So=class uc extends qa{static defaultOptions={width:.03,color:0,stage:"afterOpaque",description:"Draws expanded back faces around opted-in meshes as an ink outline."};constructor(t={}){let{width:r,color:o,...s}={...uc.defaultOptions,...$(t)},i=new dt;i.depthTest=!0,i.culling=!0,i.clockwiseFrontFace=!0,i.blend=!1,super({...s,name:"outline",descriptor:{shaderDescriptor:hc({color:o,extrude:r}),state:i}})}};function dc(e){let t=new Float32Array(e.length*9),r=new Float32Array(e.length*9),o=new Float32Array(e.length*6);return e.forEach((s,i)=>{let n=s[0],a=s[1],c=s[2],l=[a[0]-n[0],a[1]-n[1],a[2]-n[2]],u=[c[0]-n[0],c[1]-n[1],c[2]-n[2]],h=l[1]*u[2]-l[2]*u[1],d=l[2]*u[0]-l[0]*u[2],m=l[0]*u[1]-l[1]*u[0],f=Math.hypot(h,d,m)||1;s.forEach((p,g)=>{t.set(p,i*9+g*3),r.set([h/f,d/f,m/f],i*9+g*3),o.set([g===1?1:0,g===2?1:0],i*6+g*2)})}),new k({positions:t,normals:r,uvs:o,indices:Uint16Array.from({length:e.length*3},(s,i)=>i)})}function Mr(e,t,r,o,s=.62){let i=(l,u)=>Array.from({length:e},(h,d)=>{let m=d/e*Math.PI*2+Math.PI/e;return[Math.sin(m)*u,l,Math.cos(m)*u]}),n=i(r*s,t),a=i(-o*(s*.7),t),c=[];for(let l=0;l<e;l++){let u=(l+1)%e;c.push([n[l],n[u],[0,r,0]],[a[l],a[u],n[u]],[a[l],n[u],n[l]],[a[u],a[l],[0,-o,0]])}return dc(c)}function ae(e,t,r=[0,0]){let s=e.reduce((a,[c,l],u)=>{let[h,d]=e[(u+1)%e.length];return a+c*d-h*l},0)<0?[...e].reverse():e,i=t/2,n=[];for(let a=0;a<s.length;a++){let[c,l]=s[a],[u,h]=s[(a+1)%s.length];n.push([[r[0],r[1],i],[c,l,i],[u,h,i]],[[r[0],r[1],-i],[u,h,-i],[c,l,-i]],[[c,l,i],[c,l,-i],[u,h,-i]],[[c,l,i],[u,h,-i],[u,h,i]])}return dc(n)}function nh(e,t=6){let r=s=>e[Math.max(0,Math.min(e.length-1,s))],o=[];for(let s=0;s<e.length-1;s++){let[i,n,a,c]=[r(s-1),r(s),r(s+1),r(s+2)];for(let l=0;l<t;l++){let u=l/t,h=d=>.5*(2*n[d]+(a[d]-i[d])*u+(2*i[d]-5*n[d]+4*a[d]-c[d])*u*u+(3*n[d]-i[d]-3*a[d]+c[d])*u*u*u);o.push([Math.max(0,h(0)),h(1)])}}return o.push(r(e.length-1)),o}function mc(e,t=48){let r=nh(e),o=r.length,s=t+1,i=new Float32Array(o*s*3),n=new Float32Array(o*s*3),a=new Float32Array(o*s*2);for(let l=0;l<o;l++){let[u,h]=r[l],[d,m]=r[Math.max(0,l-1)],[f,p]=r[Math.min(o-1,l+1)],g=Math.hypot(p-m,f-d)||1,_=(p-m)/g,w=-(f-d)/g;for(let v=0;v<s;v++){let x=v/t*Math.PI*2,b=l*s+v;i.set([Math.sin(x)*u,h,Math.cos(x)*u],b*3),n.set([Math.sin(x)*_,w,Math.cos(x)*_],b*3),a.set([v/t,l/(o-1)],b*2)}}let c=[];for(let l=0;l<o-1;l++)for(let u=0;u<t;u++){let h=l*s+u,d=h+s;c.push(h,h+1,d+1,h,d+1,d)}return new k({positions:i,normals:n,uvs:a,indices:new Uint16Array(c)})}var Vt=(e,t,r)=>Array.from({length:e*2},(o,s)=>{let i=s/(e*2)*Math.PI*2+Math.PI/2,n=s%2?r:t;return[Math.cos(i)*n,Math.sin(i)*n]}),Tt=e=>Array.from({length:28},(t,r)=>{let o=r/28*Math.PI*2;return[16*Math.sin(o)**3*e/16,(13*Math.cos(o)-5*Math.cos(2*o)-2*Math.cos(3*o)-Math.cos(4*o)+3)*e/16]}),fc=(e,t)=>[...Array.from({length:12},(r,o)=>{let s=o/12;return[s*e,Math.sin(s*Math.PI)**.9*t]}),...Array.from({length:12},(r,o)=>{let s=1-o/12;return[s*e,-(Math.sin(s*Math.PI)**.9)*t*.7]})],Do=(e,t,r)=>Array.from({length:e*4},(o,s)=>{let i=s/(e*4)*Math.PI*2,n=s%4<2?t:r;return[Math.cos(i)*n,Math.sin(i)*n]});var Se=(e,t,r)=>{let o=new oe(e).toNumber(),s=new oe(t).toNumber(),i=n=>Math.round((o>>n&255)*(1-r)+(s>>n&255)*r)<<n;return i(16)|i(8)|i(0)};function pc(e){let t=new Map,r=new Map,o=(i,n)=>r.get(i)??r.set(i,n()).get(i),s={recipe:e,skin(i=e.color){return o(`skin ${i}`,()=>{switch(e.finish){case"soft":return new le({baseColor:i,roughness:.82,sheen:{color:Se(i,16777215,.5),roughness:.45}});case"toon":return new To({baseColor:i,bands:3,rimIntensity:.35,outline:!0});case"metal":return new le({baseColor:i,metallic:.95,roughness:.26});case"glass":return new le({baseColor:Se(i,16777215,.25),roughness:.06,ior:1.45,transmission:{factor:.82,thickness:.7},emissive:{color:i,strength:.12}});case"holo":return new le({baseColor:i,alpha:.42,alphaMode:"blend",roughness:.3,emissive:{color:i,strength:.75}});default:return new le({baseColor:i,roughness:.24,clearcoat:{factor:1,roughness:.12}})}})},gloss:(i,n=.12,a=0)=>o(`gloss ${i} ${n} ${a}`,()=>new le({baseColor:i,roughness:n,metallic:a})),light:(i,n=1.7)=>o(`light ${i} ${n}`,()=>new le({baseColor:0,roughness:1,emissive:{color:i,strength:e.glow?n:Math.min(n,1)}})),water:()=>o("water",()=>new le({baseColor:9425919,roughness:.08,emissive:{color:2789344,strength:.5}})),flat:(i,n=1)=>o(`flat ${i} ${n}`,()=>new Rt({baseColor:i,alpha:n,alphaMode:n<1?"blend":"opaque",doubleSided:!0})),geo:(i,n)=>t.get(i)??t.set(i,n()).get(i),destroy(){for(let i of r.values())i.destroy();for(let i of t.values())i.destroy();r.clear(),t.clear()},ball:()=>s.geo("ball",()=>new po({radius:1,widthSegments:40,heightSegments:28})),mesh(i,n,a,c=[0,0,0],l=1,u){let h=new ue({geometry:n,material:a});return h.position.set(...c),typeof l=="number"?h.scale.set(l,l,l):h.scale.set(...l),u&&h.rotation.set(...u),i.addChild(h),h},group(i,n=[0,0,0]){let a=new W;return a.position.set(...n),i.addChild(a),a},arc(i,n,a,c,l,u,h=[0,0,0]){let d=s.group(i,h);d.rotation.z=l+c/2,s.mesh(d,s.geo(`arc ${n} ${a} ${c}`,()=>new Lt({radius:n,tube:a,arc:c,radialSegments:10,tubularSegments:36})),u,[0,0,0],1,[Math.PI/2,0,0]);for(let m of[0,-c])s.mesh(d,s.ball(),u,[Math.cos(m)*n,Math.sin(m)*n,0],a);return d}};return s}function Ct(e,t,r){let o=e.group(t),s=r.w*.34,i=[-1,1].map(h=>{let d=e.group(o,[h*r.gap,r.y,r.z]);d.rotation.y=h*Math.atan2(r.gap,Math.max(.2,r.z))*.7;let m=e.group(d);if(e.mesh(m,e.ball(),r.ink,[0,0,0],[r.w,r.h,r.w*.45]),r.spark){let w=e.flat(16777215);e.mesh(m,e.ball(),w,[-r.w*.28,r.h*.32,r.w*.42],r.w*.26),e.mesh(m,e.ball(),w,[r.w*.3,-r.h*.3,r.w*.4],r.w*.12)}let f=e.arc(d,r.w*.9,s,Math.PI*.8,-Math.PI/2,r.ink,[0,r.w*.4,r.w*.2]),p=e.arc(d,r.w*.95,s,Math.PI*.85,Math.PI/2,r.ink,[0,-r.w*.35,r.w*.2]),g=e.mesh(d,e.geo(`heart ${r.w}`,()=>ae(Tt(r.w*1.35),r.w*.4)),e.light(16732043,1.3),[0,0,r.w*.3]),_=e.mesh(d,e.geo(`brow ${r.w}`,()=>new Qe({radius:s*.8,height:r.w*1.5})),r.ink,[0,r.h*1.25,r.w*.2],1,[0,0,Math.PI/2-h*.45]);return{g:d,open:m,closed:f,happy:p,love:g,brow:_}}),n=e.group(o,[0,r.mouthY,r.mouthZ]),a=r.w*.85,c={smile:e.arc(n,a,s*.75,Math.PI*.62,-Math.PI/2,r.ink,[0,a*.55,0]),grin:e.group(n),open:e.group(n),flat:e.group(n),sad:e.arc(n,a,s*.75,Math.PI*.6,Math.PI/2,r.ink,[0,-a*.9,0]),o:e.group(n)},l=Array.from({length:17},(h,d)=>[Math.cos(Math.PI+d/16*Math.PI)*a*.95,Math.sin(Math.PI+d/16*Math.PI)*a*.9]);e.mesh(c.grin,e.geo(`grin ${a}`,()=>ae(l,r.w*.3,[0,-a*.35])),r.ink,[0,a*.3,0]);let u=e.mesh(c.open,e.ball(),r.ink,[0,0,0],[a*.5,a*.45,r.w*.2]);return e.mesh(c.flat,e.geo(`flat ${a}`,()=>new Qe({radius:s*.75,height:a*.85})),r.ink,[0,0,0],1,[0,0,Math.PI/2]),e.mesh(c.o,e.ball(),r.ink,[0,0,0],[a*.28,a*.32,r.w*.2]),h=>{let d=r.slide??.4;o.position.set(h.look.x*r.w*d,h.look.y*r.w*d,0);for(let m of i){let f=h.eyes==="closed"||h.blink>.82&&h.eyes!=="happy"&&h.eyes!=="heart";m.open.visible=!f&&h.eyes!=="happy"&&h.eyes!=="heart",m.closed.visible=f,m.happy.visible=h.eyes==="happy",m.love.visible=h.eyes==="heart",m.brow.visible=h.eyes==="sad";let p=h.eyes==="wide"?1.18:h.eyes==="sad"?.82:1,g=(h.eyes==="narrow"?.48:p)*(1-h.blink*.9);m.open.scale.set(p,Math.max(.08,g),1)}for(let[m,f]of Object.entries(c))f.visible=m===h.mouth;u.scale.set(a*(.38+h.talk*.2),a*(.14+h.talk*.6),r.w*.2)}}function gc(e,t){let r=e.recipe.accent,o=new Map,s={dots:()=>{let n=i,a=[0,1,2].map(c=>e.mesh(n,e.ball(),e.light(Se(r,16777215,.35),1.8),[.72+c*.27,.92+c*.16,.4],.07+c*.025));return(c,l,u)=>a.forEach((h,d)=>{let m=Math.max(0,Math.sin(u*4-d*.9));h.position.y=.9+d*.17+m*.1})},gear:()=>{let n=i,a=e.mesh(n,e.geo("gear",()=>ae(Do(9,.27,.2),.1)),e.gloss(Se(r,16777215,.2),.25,.8),[1.02,-.72,.75]);e.mesh(a,e.ball(),e.gloss(1315871),[0,0,.05],[.08,.08,.05]);let c=e.mesh(n,e.geo("gear small",()=>ae(Do(7,.17,.12),.08)),e.gloss(14146536,.3,.8),[.72,-1.02,.75]);return(l,u,h)=>{a.rotation.z=h*2.4,c.rotation.z=-h*3.8+.2}},pencil:()=>{let n=i,a=e.group(n,[.8,-.8,.95]);e.mesh(a,e.geo("shaft",()=>new Qe({radius:.075,height:.5})),e.gloss(16763196,.35),[0,.1,0]),e.mesh(a,e.geo("tip",()=>new yt({radius:.075,height:.18})),e.gloss(15781792,.7),[0,-.3,0],1,[Math.PI,0,0]),e.mesh(a,e.ball(),e.gloss(16740261,.4),[0,.43,0],.08);let c=[0,1,2,3,4].map(l=>e.mesh(n,e.ball(),e.light(r,1.6),[.25+l*.13,-1.14,.95],.032));return(l,u,h)=>{let d=Math.sin(h*8.4);a.position.set(.62+h*.35%1*.4,-.76+Math.abs(d)*.05,.95),a.rotation.z=-.65+d*.12,c.forEach((m,f)=>{m.visible=h*4%6>f})}},question:()=>{let n=i,a=e.group(n,[.98,.86,.55]),c=e.light(16761400,1.5);return e.arc(a,.14,.05,Math.PI*1.45,Math.PI*.3,c,[0,.14,0]),e.mesh(a,e.geo("stem",()=>new Qe({radius:.05,height:.08})),c,[0,-.06,0]),e.mesh(a,e.ball(),c,[0,-.24,0],.062),(l,u,h)=>{a.rotation.z=Math.sin(h*3)*.18;let d=1+Math.abs(Math.sin(h*2.6))*.18;a.scale.set(d,d,d)}},confetti:()=>{let n=i,a=[16740261,16765286,6219432,5032432,9141503],c=Array.from({length:34},(u,h)=>{let d=h*2.39996,m=1.1+h*7%10/9;return{a:d,speed:m,mesh:e.mesh(n,e.geo("bit",()=>new mo),e.light(a[h%a.length],1.1),[0,0,0],[.11,.06,.015])}}),l=[-1,1].map(u=>e.mesh(n,e.geo("star",()=>ae(Vt(5,.17,.075),.06)),e.light(16765286,1.7),[u*1.05,.7,.5]));return(u,h,d,m)=>{let f=h.animate?m%2.6:.55;c.forEach((p,g)=>{p.mesh.visible=f<1.8,p.mesh.position.set(Math.cos(p.a)*p.speed*f,Math.sin(p.a)*p.speed*f*.8+f*.9-f*f*.95,.5+Math.sin(g)*.4),p.mesh.rotation.set(d*5+g,d*3+g*2,g)}),l.forEach((p,g)=>{p.rotation.y=Math.sin(d*3+g)*.7;let _=Math.min(1,m*4)*(.8+Math.abs(Math.sin(d*5+g*2))*.35);p.scale.set(_,_,_)})}},drop:()=>{let n=i,a=e.water(),c=e.group(n,[.88,.55,.75]);return e.mesh(c,e.ball(),a,[0,0,0],.11),e.mesh(c,e.geo("tear",()=>new yt({radius:.104,height:.2})),a,[0,.12,0]),(l,u,h,d)=>{let m=u.animate?d%1.5/1.5:.2;c.position.y=.72-m*m*.55;let f=m>.92?(1-m)*12:1;c.scale.set(f,f,f)}},zzz:()=>{let n=i,a=[[-.5,.5],[.5,.5],[.5,.28],[-.1,-.26],[.5,-.26],[.5,-.5],[-.5,-.5],[-.5,-.28],[.1,.26],[-.5,.26]],c=[0,1,2].map(()=>{let l=e.group(n),u=e.light(12108543,1.4),h=e.geo("zbar",()=>ae([[-.5,-.12],[.5,-.12],[.5,.12],[-.5,.12]],.2));return e.mesh(l,h,u,[0,.4,0]),e.mesh(l,h,u,[0,-.4,0]),e.mesh(l,h,u,[0,0,0],[1.2,1,1],[0,0,Math.atan2(a[2][1]-a[3][1]+.2,.9)]),l});return(l,u,h)=>c.forEach((d,m)=>{let f=u.animate?(h*.35+m/3)%1:.2+m*.3;d.position.set(.7+f*.55+Math.sin(f*6)*.08,.55+f*.75,.6);let p=(.1+f*.17)*(f>.85?(1-f)/.15:1);d.scale.set(p,p,p)})},waves:()=>{let n=i,a=[-1,1].flatMap(c=>[0,1,2].map(l=>({side:c,i:l,a:e.arc(n,.17+l*.14,.026,Math.PI*.55,c>0?0:Math.PI,e.light(r,1.5),[c*1,.1,.4])})));return(c,l,u)=>a.forEach(({side:h,i:d,a:m})=>{let f=c.mouth==="open",p=((f?u*2.2:-u*1.8)%1+1)%1;m.visible=(f||h<0)&&(!l.animate||Math.abs(p*3-d)<1.3)})},heart:()=>{let n=i,a=e.mesh(n,e.geo("big heart",()=>ae(Tt(.2),.12)),e.light(16732043,1.4),[.9,.7,.7]);return(c,l)=>{let u=l.events.find(d=>d.name==="poke")?.age??0;a.position.y=.55+u*.75;let h=Math.min(1,u*6)*(1-Math.max(0,u-.55)*2.6);a.scale.set(Math.max(.01,h),Math.max(.01,h),Math.max(.01,h)),a.rotation.y=Math.sin(u*9)*.5}}},i=null;return(n,a)=>{for(let u of n.props)o.has(u)||(i=e.group(t),o.set(u,{g:i,move:s[u]()}));let c=a.animate?a.time:1.2,l=a.animate?a.since:1.2;for(let[u,h]of o)h.g.visible=n.props.includes(u),h.g.visible&&h.move(n,a,c,l)}}var Po=(e,t,r)=>e.geo(`capsule ${t} ${r}`,()=>new Qe({radius:t,height:r,radialSegments:24})),Ut=(e,t,r)=>e.geo(`cone ${t} ${r}`,()=>new yt({radius:t,height:r,radialSegments:32})),Je=(e,t,r)=>e.geo(`rod ${t} ${r}`,()=>new fo({radiusTop:t,radiusBottom:t,height:r})),xe=(e,t,r)=>e.geo(`ring ${t} ${r}`,()=>new Lt({radius:t,tube:r,tubularSegments:64})),ah=(e,t)=>{let r=e.skin(),o=e.skin(e.recipe.accent),s=e.gloss(724248,.08),i=e.light(e.recipe.accent,2.1),n=e.group(t,[0,.28,0]);e.mesh(n,e.ball(),r,[0,0,0],[.98,.82,.82]),e.mesh(n,e.ball(),s,[0,-.02,.36],[.76,.56,.54]);let a=Ct(e,n,{gap:.28,y:.04,z:.89,mouthY:-.27,mouthZ:.87,w:.115,h:.15,ink:i,slide:.7});for(let f of[-1,1])e.mesh(n,Je(e,.25,.2),o,[f*.96,0,0],1,[0,0,Math.PI/2]),e.mesh(n,xe(e,.15,.035),i,[f*1.065,0,0],1,[0,0,Math.PI/2]);let c=e.group(n,[0,.76,0]);e.mesh(c,Je(e,.032,.34),e.gloss(10134461,.25,.9),[0,.16,0]);let l=e.mesh(c,e.ball(),i,[0,.39,0],.11),u=e.group(t,[0,-.78,0]);e.mesh(u,St(e,"torso",[[0,-.36],[.26,-.32],[.42,-.12],[.45,.08],[.34,.24],[.16,.3],[0,.31]]),r);let h=e.mesh(u,e.ball(),i,[0,.01,.42],[.1,.1,.05]),d=[-1,1].map(f=>e.mesh(u,Po(e,.11,.18),r,[f*.66,-.02,.1],1,[0,0,f*.5])),m=e.mesh(u,Ut(e,.17,.36),e.light(e.recipe.accent,1.8),[0,-.56,0],1,[Math.PI,0,0]);return{head:n,anchors:{top:.82,eyes:{y:.04,z:.98,gap:.28,size:.2},ears:{x:1.1,y:0},neck:{y:-.66,z:.62}},move(f,p){a(f),c.rotation.z=Math.sin(p*2.1)*.12*(1+f.spin)-Math.min(0,f.perk)*.7;let g=.1+Math.max(0,f.perk)*.035+Math.sin(p*3*(f.spin+.5))*.015;l.scale.set(g,g,g);let _=.09+Math.abs(Math.sin(p*(1+f.spin)))*.035;h.scale.set(_,_,.05);let w=(.75+Math.abs(Math.sin(p*23))*.25+Math.max(0,f.lift)*2)*f.shine;m.scale.set(.85,w,.85),d.forEach((v,x)=>{let b=x?1:-1;v.position.y=-.02+Math.sin(p*2+x*2)*.05+Math.max(0,f.perk)*(f.eyes==="happy"?.4:0),v.rotation.z=b*(.5+(f.eyes==="happy"?1.4:0))})}}},St=(e,t,r)=>e.geo(t,()=>mc(r)),ch=(e,t)=>{let r=e.skin(),o=e.skin(Se(e.recipe.accent,16777215,.45)),s=e.gloss(1511452,.06),i=e.flat(Se(e.recipe.color,3154998,.62)),n=e.group(t,[0,-.82,-.12]);e.mesh(n,St(e,"cat body",[[0,-.52],[.5,-.48],[.66,-.24],[.56,.12],[.36,.38],[0,.45]]),r);for(let d of[-1,1])e.mesh(n,e.ball(),r,[d*.25,-.43,.5],[.19,.13,.22]);let a=e.group(n,[.46,-.28,-.2]);e.arc(a,.38,.1,Math.PI*1.05,Math.PI*.02,r,[.1,.32,0]);let c=e.group(t,[0,.22,0]);e.mesh(c,e.ball(),r,[0,0,0],[.98,.79,.8]);let l=[-1,1].map(d=>{let m=e.group(c,[d*.55,.58,0]);return e.mesh(m,Ut(e,.31,.56),r,[0,.17,0],[1,1,.62]),e.mesh(m,Ut(e,.19,.38),o,[0,.12,.13],[1,1,.4]),m}),u=Ct(e,c,{gap:.36,y:.02,z:.73,mouthY:-.34,mouthZ:.76,w:.15,h:.18,ink:s,spark:!0,slide:.35});e.mesh(c,e.geo("nose",()=>ae(Tt(.075),.06)),o,[0,-.19,.8],1,[0,0,Math.PI]);for(let d of[-1,1]){for(let[m,f]of[[0,.12],[1,-.1]])e.mesh(c,Je(e,.008,.44),i,[d*.84,-.18-m*.12,.52],1,[0,d*.45,Math.PI/2+d*f]);e.mesh(c,e.ball(),e.flat(16743836,.42),[d*.6,-.2,.6],[.13,.075,.03],[0,d*.7,0])}e.mesh(t,xe(e,.44,.065),e.skin(e.recipe.accent),[0,-.5,-.05],[1,1,.92],[.16,0,0]);let h=e.mesh(t,e.ball(),e.gloss(16763981,.18,1),[0,-.62,.43],.12);return{head:c,anchors:{top:.8,eyes:{y:.02,z:.88,gap:.36,size:.22},ears:{x:.98,y:.05},neck:{y:-.62,z:.55}},move(d,m){u(d),l.forEach((f,p)=>{let g=p?1:-1,_=(m+p*1.7)%5.3<.18?.2:0;f.rotation.z=-g*(.34-d.perk*.2+_)+(d.perk<0?g*d.perk*.5:0)}),a.rotation.z=Math.sin(m*(1+d.spin*1.4))*.28,h.position.x=Math.sin(m*2.6)*.04*(1+d.spin)}}},lh=(e,t)=>{let r=e.skin(),o=e.skin(e.recipe.accent),s=e.gloss(1057562,.08),i=e.group(t,[0,-.12,0]);e.mesh(i,St(e,"drop",[[0,-.98],[.5,-.9],[.8,-.62],[.9,-.2],[.83,.22],[.63,.58],[.34,.8],[.1,.92],[0,.94]]),r);let n=Ct(e,i,{gap:.3,y:0,z:.9,mouthY:-.27,mouthZ:.9,w:.11,h:.14,ink:s,spark:!0});for(let h of[-1,1])e.mesh(i,e.ball(),e.flat(16748456,.5),[h*.55,-.18,.7],[.12,.07,.03],[0,h*.66,0]),e.mesh(i,Po(e,.09,.24),r,[h*.84,-.45,.2],1,[0,0,h*.75]);let a=e.group(i,[0,.9,0]);e.mesh(a,Je(e,.04,.3),o,[0,.13,0]);let c=e.geo("leaf",()=>ae(fc(.62,.24),.07,[.31,0])),l=[-1,1].map(h=>e.mesh(a,c,o,[0,.27,0],[h,1,1])),u=[0,1,2,3].map(()=>e.mesh(t,c,e.light(e.recipe.accent,1.3),[0,0,0],.26));return{head:i,anchors:{top:.9,eyes:{y:0,z:1,gap:.3,size:.17},ears:{x:.95,y:-.05},neck:{y:-.74,z:.88}},move(h,d){n(h),l.forEach((m,f)=>{let p=f?1:-1;m.rotation.z=p*(.34+h.perk*.36+Math.sin(d*2.2+f)*.1)}),a.rotation.z=Math.sin(d*1.3)*.1,u.forEach((m,f)=>{let p=d*(.35+h.spin*.4)+f/4*Math.PI*2;m.position.set(Math.sin(p)*1.3,-.35+Math.sin(p*1.7+f)*.5,Math.cos(p)*.8),m.rotation.set(p,p*1.4,p*.7);let g=.2*h.shine;m.scale.set(g,g,g)})}}},hh=(e,t)=>{let r=e.skin(),o=e.gloss(854818,.06),s=e.group(t,[0,.05,0]),i=e.group(s);e.mesh(i,e.geo("gem",()=>Mr(6,.82,1.28,1.18)),r);let n=e.mesh(s,e.geo("gem core",()=>Mr(6,.26,.5,.46)),e.light(e.recipe.accent,1.5),[0,0,-.3]),a=Ct(e,s,{gap:.25,y:.06,z:.84,mouthY:-.22,mouthZ:.84,w:.1,h:.13,ink:o,spark:!0,slide:.5}),c=[0,1].map(u=>{let h=e.group(s,[0,-.1+u*.14,0]);h.rotation.set(.22-u*.5,0,u?.38:-.3);let d=e.group(h);return e.mesh(d,xe(e,1.18+u*.14,.017),e.light(Se(e.recipe.accent,16777215,.3),1.6)),e.mesh(d,e.ball(),e.light(16777215,2),[1.18+u*.14,0,0],.07),d}),l=[0,1,2,3,4].map(u=>e.mesh(t,e.geo("shard",()=>Mr(5,.55,1,.9)),r,[0,0,0],.1+u%3*.035));return{head:s,anchors:{top:1.2,eyes:{y:.06,z:.93,gap:.25,size:.16},ears:{x:.84,y:.05},neck:{y:-.62,z:.66}},move(u,h){a(u),i.rotation.y=Math.sin(h*.5)*.18;let d=u.shine*(.9+Math.sin(h*2.5)*.1);n.scale.set(d,d,d),n.rotation.y=h*u.spin,c.forEach((m,f)=>{m.rotation.y=h*(.5+u.spin)*(f?-1:1)}),l.forEach((m,f)=>{let p=h*(.2+u.spin*.45)+f/5*Math.PI*2;m.position.set(Math.sin(p)*1.38,Math.sin(p*2+f*1.3)*.55-.25+u.perk*.2,Math.cos(p)*.9),m.rotation.set(p*1.3,p,.4)})}}},uh=(e,t)=>{let r=e.skin(),o=e.skin(e.recipe.accent),s=e.skin("#ffd9c0"),i=e.skin("#8a5230"),n=e.gloss(1773604,.07),a=e.group(t,[0,-.82,0]);e.mesh(a,St(e,"robe",[[0,-.56],[.72,-.52],[.62,-.3],[.4,.2],[.24,.42],[0,.45]]),r),e.mesh(a,xe(e,.5,.05),o,[0,-.1,0]);let c=e.group(t,[0,.05,0]);e.mesh(c,e.ball(),s,[0,0,0],[.7,.64,.64]),e.mesh(c,e.ball(),i,[0,.12,-.14],[.76,.66,.66]);for(let f of[-1,1])e.mesh(c,e.ball(),i,[f*.63,-.1,.04],[.17,.34,.22]);let l=Ct(e,c,{gap:.25,y:-.04,z:.61,mouthY:-.3,mouthZ:.6,w:.1,h:.125,ink:n,spark:!0,slide:.35});for(let f of[-1,1])e.mesh(c,e.ball(),e.flat(16747660,.4),[f*.43,-.2,.47],[.1,.06,.03],[0,f*.72,0]);let u=e.group(c,[0,.42,-.03]);e.mesh(u,St(e,"brim",[[0,-.04],[.98,-.07],[1.02,-.02],[.62,.07],[0,.1]]),r),e.mesh(u,St(e,"crown",[[.62,.02],[.5,.24],[.33,.55],[.18,.82],[0,1]]),r),e.mesh(u,xe(e,.55,.06),o,[0,.15,0]);let h=e.mesh(u,e.geo("hat star",()=>ae(Vt(5,.15,.068),.08)),e.light(e.recipe.accent,1.5),[.02,.98,.04]),d=e.group(a,[.66,.06,.3]);e.mesh(d,Je(e,.035,.78),e.skin("#7a4a2a"),[0,.1,0]);let m=e.mesh(d,e.geo("wand star",()=>ae(Vt(5,.2,.09),.09)),e.light(16765286,1.9),[0,.58,0]);return e.mesh(a,e.ball(),s,[.65,0,.34],.13),e.mesh(a,e.ball(),s,[-.55,-.02,.32],.13),{head:c,anchors:{top:1.15,eyes:{y:-.04,z:.72,gap:.25,size:.16},ears:{x:.74,y:-.08},neck:{y:-.62,z:.5}},move(f,p){l(f),u.rotation.z=-.08+Math.sin(p*1.2)*.035-f.perk*.06+(f.perk<0?-f.perk*.28:0),h.rotation.y=p*(.6+f.spin),d.rotation.z=-.18+Math.sin(p*(1+f.spin*1.6))*.12*(1+f.spin)-f.perk*.2;let g=f.shine*(.9+Math.abs(Math.sin(p*(2+f.spin*2)))*.25);m.scale.set(g,g,g),m.rotation.z=p*f.spin}}},dh=(e,t)=>{let r=e.skin(),o=e.skin(e.recipe.accent),s=e.gloss(12173524,.22,1),i=e.gloss(460814,.05),n=e.group(t,[0,0,0]);e.mesh(n,e.ball(),r,[0,0,0],.9),e.mesh(n,xe(e,.9,.025),s,[0,0,0]),e.mesh(n,e.ball(),i,[0,0,.55],[.54,.54,.44]),e.mesh(n,xe(e,.55,.085),s,[0,0,.74],1,[Math.PI/2,0,0]);let a=e.group(n,[0,0,.98]),c=e.group(a);e.mesh(c,e.ball(),e.light(e.recipe.accent,1.7),[0,0,0],[.24,.24,.07]),e.mesh(c,e.ball(),i,[0,0,.065],[.09,.09,.03]),e.mesh(c,e.ball(),e.flat(16777215),[-.09,.09,.09],.036);let l=e.arc(a,.22,.055,Math.PI*.85,Math.PI/2,e.light(e.recipe.accent,1.8),[0,-.07,.06]),u=e.arc(a,.22,.045,Math.PI*.8,-Math.PI/2,e.light(e.recipe.accent,1.2),[0,.1,.06]),h=e.mesh(a,e.geo("lens heart",()=>ae(Tt(.24),.07)),e.light(16732043,1.5),[0,0,.07]),d=[1,-1].map(p=>e.mesh(a,Po(e,.075,.62),r,[0,p*.55,0],1,[0,0,Math.PI/2])),m=[-1,1].map(p=>{let g=e.group(n,[p*.98,0,0]);return e.mesh(g,e.ball(),o,[p*.12,0,0],[.17,.42,.3]),e.mesh(g,Je(e,.022,.4),s,[p*.18,.5,0],1,[0,0,-p*.5]),e.mesh(g,e.ball(),e.light(e.recipe.accent,1.8),[p*.29,.69,0],.065),g}),f=e.mesh(t,xe(e,.5,.035),e.light(e.recipe.accent,1.5),[0,-1.14,0]);return{head:n,anchors:{top:.9,eyes:{y:0,z:1.1,gap:.3,size:.2},ears:{x:1.28,y:0},neck:{y:-.74,z:.7}},move(p,g){let _=p.eyes==="closed";c.visible=!_&&p.eyes!=="happy"&&p.eyes!=="heart",l.visible=p.eyes==="happy",u.visible=_,h.visible=p.eyes==="heart";let w=p.eyes==="wide"?1.25:p.eyes==="sad"?.62:1;c.scale.set(w,w*(p.eyes==="narrow"?.45:1)*(1-p.blink*.9)*(1+p.talk*.3),1),c.position.set(p.look.x*.17,p.look.y*.15,0);let v=p.eyes==="narrow"?.55:p.eyes==="sad"?.45:p.blink;d.forEach((b,T)=>{let P=T?-1:1;b.position.y=P*(.5-v*.24),b.rotation.z=Math.PI/2+(p.eyes==="sad"?.22:0)}),m.forEach((b,T)=>{let P=T?1:-1;b.rotation.z=P*(p.perk*.42+Math.sin(g*2+T*3)*.08*(1+p.spin))}),f.rotation.set(Math.sin(g*1.4)*.18,0,Math.cos(g*1.1)*.14);let x=p.shine*(.9+Math.sin(g*(2+p.spin*3))*.1);f.scale.set(x,x,x)}}},_c={robo:ah,cat:ch,sprite:lh,crystal:hh,wizard:uh,drone:dh};function xc(e,t,r){let{anchors:o,head:s}=t,i=e.skin(e.recipe.accent);if(r==="headphones"){e.arc(s,o.ears.x+.04,.07,Math.PI,Math.PI/2,e.gloss(2303290,.3,.4),[0,o.ears.y,0]);for(let n of[-1,1])e.mesh(s,Je(e,.26,.2),i,[n*(o.ears.x+.06),o.ears.y,0],1,[0,0,Math.PI/2]),e.mesh(s,e.ball(),e.gloss(2303290,.4),[n*(o.ears.x-.04),o.ears.y,0],[.1,.3,.3])}else if(r==="glasses"){let n=e.gloss(1710632,.2,.6),a=o.eyes.size+.04;for(let c of[-1,1])e.mesh(s,xe(e,a,.028),n,[c*(a+.04),o.eyes.y,o.eyes.z+.06],1,[Math.PI/2,0,0]),e.mesh(s,e.ball(),e.flat(12576511,.14),[c*(a+.04),o.eyes.y,o.eyes.z+.05],[a,a,.02]);e.mesh(s,Je(e,.026,.1),n,[0,o.eyes.y+.04,o.eyes.z+.06],1,[0,0,Math.PI/2])}else if(r==="crown"){let n=e.gloss(16763719,.2,1),a=e.group(s,[0,o.top+.05,0]);a.rotation.z=-.14,e.mesh(a,xe(e,.34,.065),n,[0,0,0]);for(let c=0;c<5;c++){let l=c/5*Math.PI*2;e.mesh(a,Ut(e,.09,.28),n,[Math.sin(l)*.34,.17,Math.cos(l)*.34]),e.mesh(a,e.ball(),e.light(e.recipe.accent,1.4),[Math.sin(l)*.34,.33,Math.cos(l)*.34],.045)}}else if(r==="halo")e.mesh(s,xe(e,.46,.05),e.light(16769162,1.8),[0,o.top+.34,0],1,[.28,0,-.1]);else if(r==="bow"){let n=e.group(s,[0,o.neck.y-s.position.y,o.neck.z]);for(let a of[-1,1])e.mesh(n,Ut(e,.16,.32),i,[a*.17,0,0],[1,1,.55],[0,0,a*Math.PI/2]);e.mesh(n,e.ball(),i,[0,0,.02],.09)}else if(r==="flower"){let n=e.group(s,[-o.ears.x*.62,o.top*.72,o.eyes.z*.52]);for(let a=0;a<6;a++){let c=a/6*Math.PI*2;e.mesh(n,e.ball(),i,[Math.cos(c)*.15,Math.sin(c)*.15,0],[.12,.12,.06])}e.mesh(n,e.ball(),e.gloss(16765286,.3),[0,0,.06],.09)}}var Io=(e,t=-1,r=1)=>Math.max(t,Math.min(r,e)),yc=e=>1-(1-Io(e,0,1))**3;function bc(e){let t=e.animate?e.time:1.2,r=e.animate?e.since:1.2,o=yc(r/.35),s=Math.sin(t*1.7),i={x:Math.sin(t*.43)*.45+Math.sin(t*1.13)*.15,y:Math.sin(t*.31)*.25},a=(e.look?{x:Io(e.look.x),y:Io(-e.look.y)}:null)??(e.animate?i:{x:0,y:0}),c=(t+.7)%3.9,l={lift:s*.035,turn:a.x*.38,nod:-a.y*.2,lean:0,squash:1+s*.012,look:a,eyes:"open",blink:e.animate&&c<.16?Math.sin(c/.16*Math.PI):0,mouth:"smile",talk:0,perk:0,spin:.5,shine:1,props:[],tint:16777215,tinted:0},u=d=>Object.assign(l,d);switch(e.state){case"listening":u({eyes:"wide",mouth:"smile",perk:o,lean:.14*o,spin:.8,props:["waves"],shine:1.15});break;case"thinking":u({look:{x:Math.sin(t*.9)*.55,y:.7},mouth:"flat",lean:-.12*o,nod:-.16*o,turn:Math.sin(t*.9)*.18,spin:1.8,perk:.2,props:["dots"]});break;case"working":u({eyes:"narrow",mouth:"flat",lift:Math.abs(Math.sin(t*5))*.06,turn:Math.sin(t*2.4)*.22,spin:3,props:["gear"],shine:1.2});break;case"writing":u({look:{x:Math.sin(t*4.2)*.6,y:-.55},mouth:"smile",nod:.2*o,turn:Math.sin(t*4.2)*.07,lift:Math.abs(Math.sin(t*8.4))*.025,spin:2,props:["pencil"],shine:1.15});break;case"speaking":u({mouth:"open",talk:e.animate?.25+.75*Math.abs(Math.sin(t*11)*Math.sin(t*3.7+1)):.6,lift:Math.sin(t*3)*.04,spin:1.4,props:["waves"],shine:1+e.energy*.5});break;case"waiting":u({eyes:"wide",mouth:"o",lean:Math.sin(t*1.6)*.14,perk:.7,spin:.4,props:["question"],tint:16762977,tinted:.5+.5*Math.abs(Math.sin(t*2.6))});break;case"success":{let d=r<1.4?Math.abs(Math.sin(r*Math.PI*2.2))*(1-r/1.4):0;u({eyes:"happy",mouth:"grin",lift:d*.3+s*.03,squash:1-(r<1.4?Math.cos(r*Math.PI*4.4)*.05*(1-r/1.4):0),turn:r<.7&&e.animate?yc(r/.7)*Math.PI*2:a.x*.3,perk:1,spin:2.4,shine:1.5,props:["confetti"],tint:16771496,tinted:.5});break}case"failed":u({eyes:"sad",mouth:"sad",look:{x:0,y:-.6},lift:-.1*o,nod:.26*o,lean:.1*o,turn:r<.8&&e.animate?Math.sin(r*28)*.22*(1-r/.8):0,perk:-o,spin:.15,shine:.55,props:["drop"],tint:16733296,tinted:.85});break;case"asleep":u({eyes:"closed",mouth:"o",blink:0,look:{x:0,y:0},turn:0,nod:.2*o,lean:.17*o,lift:-.12*o+Math.sin(t*.9)*.03,squash:1+Math.sin(t*.9)*.025,perk:-.8*o,spin:.1,shine:.45,props:["zzz"],tint:8031487,tinted:.35});break}let h=e.events.find(d=>d.name==="poke"&&d.age<.9);if(h){let d=Math.sin(h.age*Math.PI*5)*(1-h.age/.9);u({eyes:"heart",mouth:"grin",squash:1-d*.12,lift:l.lift+Math.max(0,d)*.14,perk:1,props:[...l.props.filter(m=>m!=="zzz"),"heart"]})}return l}var Rr=512,mh=32,et={backend:"",frames:0,ms:0,scenes:0},Oe=null,Bo=null,Ro=null,ye=new Map;function fh(){let e=(t,r,o)=>{let s=document.createElement("canvas");s.width=s.height=128;let i=s.getContext("2d"),n=i.createLinearGradient(0,0,0,128);n.addColorStop(0,t),n.addColorStop(1,r),i.fillStyle=n,i.fillRect(0,0,128,128),i.filter="blur(6px)";for(let[a,c,l,u,h]of o)i.fillStyle=h,i.fillRect(a,c,l,u);return Z.from(s).source};return _e.from({faces:{left:e("#5a5f86","#15131f",[[24,14,34,90,"#ffd9f0"]]),right:e("#5a5f86","#15131f",[[70,20,26,80,"#bfe4ff"]]),top:e("#c9d2ff","#8f96c4",[[28,28,72,72,"#ffffff"]]),bottom:e("#241d30","#0c0a12",[]),front:e("#6a6f96","#1b1826",[[14,12,40,34,"#ffffff"]]),back:e("#454a6c","#131119",[[50,40,30,60,"#8f7bff"]])}})}async function ph(){let e=async o=>{let s=new Zo;return await s.init({preference:o,width:Rr,height:Rr,backgroundAlpha:0,antialias:!0,autoStart:!1,preserveDrawingBuffer:!0,useBackBuffer:!0,hello:!1}),s},t;try{t=await e("webgpu")}catch(o){console.info("avatar-pixijs3d: WebGPU is not usable here, trying WebGL2",o),t=await e("webgl")}let r=t.renderer;if(!r.gpu&&!(typeof WebGL2RenderingContext=="function"&&r.gl instanceof WebGL2RenderingContext))throw t.destroy(),new Error("neither WebGPU nor WebGL2 works here");et.backend=r.gpu?"WebGPU":"WebGL2",r.gpu?.device.lost.then(()=>{Oe===t&&vc()}),t.canvas.addEventListener("webglcontextlost",()=>{Oe===t&&vc()}),Oe=t,Ro=fh()}function vc(){let e=Oe;Oe=null,Bo=null,ye.clear(),Ro=null,et.scenes=0;try{e?.destroy()}catch{}}function gh(){return Oe?Promise.resolve():Bo??=ph().catch(e=>{throw Bo=null,e})}function _h(e,t,r){let o=t.height,[s,i]=Lo[e.backdrop],n=e.finish==="toon"?.42:1,a=[];e.finish==="toon"&&a.push(new So({width:.022,color:1446438})),r&&a.push(new Co({threshold:.92,intensity:.55,radius:.7}));let c=e.finish==="metal"||e.finish==="glass",l=new Ot({width:t.width,height:t.height,passes:a,toneMapping:"none",composite:e.finish==="glass",background:{skyColor:s,groundColor:i},environment:c?Ro:{skyColor:15265023,groundColor:Se(i,6969984,.6),intensity:e.finish==="toon"?.55:.85}});l.camera.fov=28;let u=Math.max(1,t.height/t.width*.98),h=t.inset*7.2*u*Math.tan(14*Math.PI/180)*1.15;l.camera.position.set(0,.22-h,7.2*u),l.camera.lookAt({x:0,y:-h,z:0});let d=new ct({color:16774378,intensity:2.1*n});d.position.set(-2.4,3.2,6),l.root.addChild(d),d.lookAt({x:0,y:0,z:0});let m=new bt({color:e.accent,intensity:9*n,range:12});m.position.set(2.6,1.2,-1.6),l.root.addChild(m);let f=new bt({color:16777215,intensity:0,range:10});f.position.set(-1.2,-.4,2.6),l.root.addChild(f);let p=pc(e),g=new W,_=new W;l.root.addChild(g,_);let w=_c[e.kind](p,g);xc(p,w,e.accessory);let v=gc(p,_),x=new Ko;return x.addChild(l),{holder:x,view:l,pose(b){let T=bc(b),P=b.animate?b.time:1.2;g.position.set(0,T.lift,0),g.rotation.set(T.nod*.5,T.turn*.55,T.lean*.6),g.scale.set(2-T.squash,T.squash,2-T.squash),w.head.rotation.set(T.nod*.5,T.turn*.45,T.lean*.4),w.move(T,P),f.color=T.tint,f.intensity=T.tinted*11*n,m.intensity=9*T.shine*n,v(T,b)},destroy(){l.destroy({children:!0}),x.destroy();for(let b of a)b.destroy?.();p.destroy()}}}var xh=192,yh=1e3/15,wc=new WeakMap,Mo=!0;function bh(e,t){let r=Eo(e),o=`${t.width}x${t.height} ${t.inset} ${JSON.stringify(r)}`,s=ye.get(o);for(s?ye.delete(o):s=_h(r,t,r.glow&&Mo),ye.set(o,s);ye.size>mh;){let[i,n]=ye.entries().next().value;ye.delete(i),n.destroy()}return et.scenes=ye.size,{key:o,scene:s}}var vh=e=>[64,96,128,192,256,384,Rr].find(t=>t>=e)??Rr;function wh(e,t,r,o,s,i,n=0){if(!Oe)return gh().catch(()=>{}),!1;let a=vh(Math.round(Math.max(o,s)*i)),c=Math.max(o,s)||1,l={width:Math.max(1,Math.round(a*o/c)),height:Math.max(1,Math.round(a*s/c)),inset:n},u=performance.now(),h=[0,0,o,s],d=a<=xh&&r.animate&&!r.events.length,m=d?`${r.state} ${l.width}x${l.height} ${n} ${JSON.stringify(t)}`:"",f=d?wc.get(e.canvas):void 0;if(f&&f.what===m&&u-f.at<yh)return e.drawImage(f.picture,...h),!0;let p=ye.size,{key:g,scene:_}=bh(t,l),w=ye.size!==p;try{_.pose(r),Oe.renderer.render({container:_.holder,clear:!0})}catch(x){if(!Mo)throw x;return console.warn("avatar-pixijs3d: drawing without glow",x),Mo=!1,ye.delete(g),_.destroy(),wh(e,t,r,o,s,i,n)}let v=Oe.canvas;if(e.drawImage(v,0,0,l.width,l.height,...h),d){let x=f??{picture:document.createElement("canvas"),at:0,what:""};(x.picture.width!==l.width||x.picture.height!==l.height)&&(x.picture.width=l.width,x.picture.height=l.height);let b=x.picture.getContext("2d");b.clearRect(0,0,l.width,l.height),b.drawImage(v,0,0,l.width,l.height,0,0,l.width,l.height),x.at=u,x.what=m,wc.set(e.canvas,x)}return w||(et.frames++,et.ms+=(performance.now()-u-et.ms)*(et.frames<20?1/et.frames:.05)),!0}export{wh as draw,gh as ready,et as stats,vh as step};
