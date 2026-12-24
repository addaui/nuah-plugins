import{P as T,R as _,T as g,U as I,W as S,da as b,ga as y,ia as h,s as m}from"./chunk-V7GFN4T4.js";import{H as p,J as d}from"./chunk-KJG2OYBJ.js";var R=1,F=4294967295,D=class{data;_source;_texture;_capacity=0;constructor(e=256){this.ensureCapacity(e)}get texture(){return this._texture}get capacity(){return this._capacity}ensureCapacity(e){if(e<=this._capacity)return;let n=Math.max(256,this._capacity);for(;n<e;)n*=2;this._capacity=n;let o=Math.min(n,b),c=Math.ceil(n/o);if(this.data=new Uint32Array(o*c*R).fill(F),!this._source){this._source=new p({resource:this.data,width:o,height:c,format:"r32uint",scaleMode:"nearest",alphaMode:"no-premultiply-alpha",label:"InstanceIndex"}),this._texture=new d({source:this._source});return}this._source.resource=this.data,(this._source.width!==o||this._source.height!==c)&&this._source.resize(o,c)}upload(e,n){e<n&&y(this._source,e,n)}unload(){this._source?.unload()}destroy(){this._texture&&(this._texture.destroy(!0),this._texture=null,this._source=null,this.data=null)}};var G=6,$=["x","y","z","w"],l=e=>({texel:e>>2,component:$[e&3]}),B=l(16),v=l(18),M=l(20),w=l(17);function E(e){return{name:e?"instanceFetchMaterial":"instanceFetch",bindings:{global:{uMeshStoreTexture:"texture_2d<u32>",uRenderInstanceTexture:"texture_2d<u32>",batchTransform:{uBatchWorldMatrix:"mat4x4<f32>"}}},gl:{vertex:{header:`
      uniform int uInstanceBase;

      uvec4 fetchStoreTexel(int texel) {
        return texelFetch(uMeshStoreTexture, ${h("texel")}, 0);
      }
      `,input:`
      int instanceSlot = uInstanceBase + gl_InstanceID;
      uvec4 renderInstance = texelFetch(uRenderInstanceTexture, ${h("instanceSlot")}, 0);

      int storeTexel = int(renderInstance.x) * ${G};

      modelMatrix = uBatchWorldMatrix * mat4(
        uintBitsToFloat(fetchStoreTexel(storeTexel)),
        uintBitsToFloat(fetchStoreTexel(storeTexel + 1)),
        uintBitsToFloat(fetchStoreTexel(storeTexel + 2)),
        uintBitsToFloat(fetchStoreTexel(storeTexel + 3)));

      uvec4 indexLanes = fetchStoreTexel(storeTexel + ${B.texel});
      float bonePitIndex = float(indexLanes.${B.component});
      vec2 morphData = vec2(
        float(fetchStoreTexel(storeTexel + ${M.texel}).${M.component}),
        float(int(indexLanes.${v.component})));
      ${e?`vMaterialIndex = indexLanes.${w.component};`:""}
      `}}}}var C=E(!1),N=E(!0);function X(e,n){let o=Object.create(null),c=m(n);for(let{name:s}of c)o[s]={resources:Object.create(null),storages:Object.create(null),uniformBuffers:Object.create(null),uniformGroups:Object.create(null)};for(let s of e)if(s.bindings)for(let[u,a]of Object.entries(s.bindings)){let t=o[u];if(t)for(let{name:i,spec:r,uniformGroup:O}of _(a,u)){let f=T(r);g.has(f)?t.resources[i]=!0:I(f)?t.storages[i]=!0:S(f)?t.uniformBuffers[i]=!0:t.uniformGroups[O]=!0}}let x={};return c.forEach(({name:s},u)=>{let a=o[s],t={},i=0;a.uniformGroups[s]&&(t[i++]=s);for(let r in a.resources)t[i++]=r;for(let r in a.storages)t[i++]=r;for(let r in a.uniformBuffers)t[i++]=r;for(let r in a.uniformGroups)r!==s&&(t[i++]=r);x[u]=t}),x}export{D as a,C as b,N as c,X as d};
