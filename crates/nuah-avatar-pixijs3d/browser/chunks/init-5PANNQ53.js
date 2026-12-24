import{c as Ot,d as P,e as kt,f as dr}from"./chunk-IRMC743B.js";import{$ as vt,Aa as Rt,Ab as N,Bb as ir,D as lt,E as C,Eb as sr,Fa as $t,Fb as ur,Ga as Lt,Gb as cr,Hb as lr,Ib as Pe,Jb as ue,Ka as Et,Kb as ce,La as At,Lb as pr,Ma as Ft,Mb as fr,Nb as Te,Oa as _e,Ob as mr,P as dt,Pa as k,Pb as gr,Q as pt,Qa as W,Qb as hr,R as te,Ra as I,S as re,Sa as Vt,Sb as br,T as ft,Ta as Nt,Tb as xr,U as mt,Ua as De,Ub as vr,V as gt,Vb as Sr,W as ht,Wa as ne,Wb as wr,X as bt,Xa as Ge,Xb as yr,Y as xt,Ya as Ut,Za as zt,_ as oe,aa as St,ba as wt,bb as jt,cb as Wt,fb as Ht,g as Q,gb as Ce,hb as qt,ib as Yt,ja as yt,la as Bt,lb as Kt,ma as _t,mb as ae,na as Dt,nb as Xt,oa as Gt,ob as Jt,pa as Ct,pb as Zt,qb as Qt,ra as Pt,rb as er,s as ee,sa as Tt,sb as tr,t as ye,tb as rr,u as Be,ub as or,v as it,vb as nr,w as st,wb as ar,x as ut,xb as ie,y as ct,ya as Mt,yb as V,za as It,zb as se}from"./chunk-V7GFN4T4.js";import"./chunk-K2WRZXG3.js";import"./chunk-OWYIAMQ3.js";import"./chunk-HDLRHFKP.js";import"./chunk-CPNFRVTI.js";import"./chunk-BQR4HUIC.js";import"./chunk-ASWCNHML.js";import"./chunk-UCOUIP2Z.js";import{w as at}from"./chunk-CYUNBYWR.js";import"./chunk-CN4AE5E7.js";import"./chunk-TMRHNRD3.js";import"./chunk-D54TM2C4.js";import"./chunk-CBINZJWX.js";import"./chunk-2HENXSLV.js";import"./chunk-TWX5D7CF.js";import{A as Se,J as we,Q as tt,R as A,S as rt,U as ot,W as nt,X as F,a as _,b as Ze,e as ve,g as B,q as Z,t as Qe,y as et}from"./chunk-KJG2OYBJ.js";import"./chunk-Y6SLVHK3.js";var Br=`
struct DrawArgs {
  indexCount: u32,
  instanceCount: atomic<u32>,
  firstIndex: u32,
  baseVertex: u32,
  firstInstance: u32,
};
`,Xr=`
${Br}
@group(0) @binding(0) var<storage, read_write> drawCalls: array<DrawArgs>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let k = gid.x;
  if (k >= arrayLength(&drawCalls)) { return; }
  atomicStore(&drawCalls[k].instanceCount, 0u);
}
`,Jr=`
${Br}
struct Frustum { planes: array<vec4<f32>, 6> };

@group(0) @binding(0) var<storage, read>       srcInstances: array<u32>;
@group(0) @binding(1) var<storage, read_write> dstInstances: array<u32>;
@group(0) @binding(2) var<storage, read_write> drawCalls:    array<DrawArgs>;
@group(0) @binding(3) var<storage, read>       store:        array<u32>;
@group(0) @binding(4) var<storage, read>       geomBounds:   array<vec4<f32>>;
@group(0) @binding(5) var<uniform>             frustum:      Frustum;

const STRIDE: u32 = 24u;
const GEOM_LANE: u32 = 18u;
const VIS_LANE: u32 = 19u;
const NO_BOUNDS: u32 = 0xffffffffu;

fn loadMatrix(base: u32) -> mat4x4<f32> {
  return mat4x4<f32>(
    bitcast<f32>(store[base + 0u]),  bitcast<f32>(store[base + 1u]),  bitcast<f32>(store[base + 2u]),  bitcast<f32>(store[base + 3u]),
    bitcast<f32>(store[base + 4u]),  bitcast<f32>(store[base + 5u]),  bitcast<f32>(store[base + 6u]),  bitcast<f32>(store[base + 7u]),
    bitcast<f32>(store[base + 8u]),  bitcast<f32>(store[base + 9u]),  bitcast<f32>(store[base + 10u]), bitcast<f32>(store[base + 11u]),
    bitcast<f32>(store[base + 12u]), bitcast<f32>(store[base + 13u]), bitcast<f32>(store[base + 14u]), bitcast<f32>(store[base + 15u]),
  );
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let i = gid.x;
  let instanceCount = arrayLength(&srcInstances);
  if (i >= instanceCount) { return; }

  let id = srcInstances[i];
  if (store[id * STRIDE + VIS_LANE] == 0u) { return; }

  var lo = 0u;
  var hi = arrayLength(&drawCalls) - 1u;
  while (lo < hi) {
    let mid = (lo + hi + 1u) >> 1u;
    if (drawCalls[mid].firstInstance <= i) { lo = mid; } else { hi = mid - 1u; }
  }

  let boundsSlot = store[id * STRIDE + GEOM_LANE];
  if (boundsSlot != NO_BOUNDS) {
    let sphere = geomBounds[boundsSlot * 2u];
    if (sphere.w >= 0.0) {
      let local = loadMatrix(id * STRIDE);
      let center = local * vec4<f32>(sphere.xyz, 1.0);
      let sx = dot(local[0].xyz, local[0].xyz);
      let sy = dot(local[1].xyz, local[1].xyz);
      let sz = dot(local[2].xyz, local[2].xyz);
      let radius = sphere.w * sqrt(max(sx, max(sy, sz)));
      for (var p = 0u; p < 6u; p = p + 1u) {
        let plane = frustum.planes[p];
        if (dot(plane.xyz, center.xyz) + plane.w < -radius) { return; }
      }
    }
  }

  let slot = atomicAdd(&drawCalls[lo].instanceCount, 1u);
  dstInstances[drawCalls[lo].firstInstance + slot] = id;
}
`,_r=class{static extension={type:[_.WebGPUSystem],name:"compute3d"};_renderer;_zeroPipeline=null;_compactPipeline=null;_zeroBinds=new WeakMap;_compactBinds=new WeakMap;_jobs=[];_jobCount=0;_destroyed=!1;constructor(e){this._renderer=e}renderStart(){this._jobCount=0}dispatch(e,t,r,o,n,s,a,u){if(a===0||u===0)return;let i=this._jobs[this._jobCount];if(!i){let c=new Float32Array(24);i=this._jobs[this._jobCount]={drawCalls:null,src:null,dst:null,store:null,bounds:null,params:new Lt({data:c,usage:ve.UNIFORM|ve.COPY_DST,label:"mesh3d_cull_frustum",shrinkToFit:!1}),paramsF32:c,commandCount:0,instanceCount:0}}i.drawCalls=e,i.src=t,i.dst=r,i.store=o,i.bounds=n,i.paramsF32.set(s),i.params.update(),i.commandCount=a,i.instanceCount=u,this._jobCount++}renderEnd(){let e=this._jobCount;if(this._jobCount=0,e===0)return;let t=this._renderer.gpu.device,r=this._renderer.buffer,o=this._zeroPipeline||this._buildPipeline(t,Xr,"_zeroPipeline"),n=this._compactPipeline||this._buildPipeline(t,Jr,"_compactPipeline"),s=t.createCommandEncoder(),a=this._jobs,u=s.beginComputePass();u.setPipeline(o);for(let c=0;c<e;c++){let l=a[c],d=r.getGPUBuffer(l.drawCalls);u.setBindGroup(0,this._zeroBindGroup(t,o,d,l.commandCount)),u.dispatchWorkgroups(Math.ceil(l.commandCount/64))}u.end();let i=s.beginComputePass();i.setPipeline(n);for(let c=0;c<e;c++){let l=a[c];i.setBindGroup(0,this._compactBindGroup(t,n,l,r)),i.dispatchWorkgroups(Math.ceil(l.instanceCount/64))}i.end(),t.queue.submit([s.finish()]);for(let c=0;c<e;c++)a[c].drawCalls=null,a[c].src=null,a[c].dst=null,a[c].store=null,a[c].bounds=null}_zeroBindGroup(e,t,r,o){let n=this._zeroBinds.get(r);if(n&&n.commandCount===o)return n.bindGroup;let s=e.createBindGroup({layout:t.getBindGroupLayout(0),entries:[{binding:0,resource:{buffer:r,offset:0,size:o*20}}]});return this._zeroBinds.set(r,{bindGroup:s,commandCount:o}),s}_compactBindGroup(e,t,r,o){let n=o.getGPUBuffer(r.src),s=o.getGPUBuffer(r.dst),a=o.getGPUBuffer(r.drawCalls),u=o.getGPUBuffer(r.store),i=o.getGPUBuffer(r.bounds),c=o.getGPUBuffer(r.params),l=this._compactBinds.get(a);if(l&&l.src===n&&l.dst===s&&l.drawCalls===a&&l.store===u&&l.bounds===i&&l.params===c&&l.commandCount===r.commandCount&&l.instanceCount===r.instanceCount)return l.bindGroup;let d=e.createBindGroup({layout:t.getBindGroupLayout(0),entries:[{binding:0,resource:{buffer:n,offset:0,size:r.instanceCount*4}},{binding:1,resource:{buffer:s,offset:0,size:r.instanceCount*4}},{binding:2,resource:{buffer:a,offset:0,size:r.commandCount*20}},{binding:3,resource:{buffer:u}},{binding:4,resource:{buffer:i}},{binding:5,resource:{buffer:c}}]});return this._compactBinds.set(a,{bindGroup:d,src:n,dst:s,drawCalls:a,store:u,bounds:i,params:c,commandCount:r.commandCount,instanceCount:r.instanceCount}),d}_buildPipeline(e,t,r){let o=e.createShaderModule({code:t}),n=e.createComputePipeline({layout:"auto",compute:{module:o,entryPoint:"main"}});return this[r]=n,n}destroy(){if(!this._destroyed){this._destroyed=!0;for(let e of this._jobs)e.params?.destroy();this._jobs=null,this._zeroPipeline=null,this._compactPipeline=null,this._zeroBinds=new WeakMap,this._compactBinds=new WeakMap,this._jobCount=0}}};var U={name:"global",structs:{Renderable:ie,RenderableInstance:se,BoneMatrix:N,GeometryData:V,Light:ir},bindings:{global:{uGlobalLightParams:"vec4<f32>",uTime:"f32",uFogColor:"vec3<f32>",uDisplayExposure:"f32",uFogParams:"vec3<f32>",uExposure:"f32",uHemisphereSky:"vec3<f32>",uHemisphereGround:"vec3<f32>",uHemisphereUp:"vec3<f32>",uLightData:"array<vec4<f32>, 128>",uShadowData:`array<vec4<f32>, ${ne*6}>`,uSampler:"sampler",uEnvironmentTexture:"texture_cube<f32>",uBrdfLutTexture:"texture_2d<f32>",uBrdfLutSampler:"sampler",uShadowMap:"texture_depth_2d_array",uShadowSampler:"sampler_comparison",uOpaqueDepthTexture:"texture_depth_2d",uOpaqueColorTexture:"texture_2d<f32>",uMaterialStorage:"texture_2d<u32>",uRenderableStorage:{type:"storage<Renderable>",visibility:"vertex"},uRenderableInstanceStorage:{type:"storage<RenderableInstance>",visibility:"vertex"},uBonePitStorage:{type:"storage<BoneMatrix>",visibility:"vertex"},uMorphStorage:{type:"storage<f32>",visibility:"vertex"},uGeometryStorage:{type:"storage<GeometryData>",visibility:"vertex"}}},gpu:{header:`
const LIGHT_DIRECTIONAL: f32 = 0.0;
const LIGHT_POINT: f32 = 1.0;
const LIGHT_SPOT: f32 = 2.0;
`}};function z(e,t){let r=e._gpuData[t.uid];if(!r){let o=Ut(e._lightDataList.data,e._shadowDataList.data);t.ubo.ensureUniformGroup(o),o.buffer.autoGarbageCollect=!1;let n=new Z;n.addressMode="repeat";let s=new Z;s.compare="less";let a=new Z;a.addressMode="clamp-to-edge";let u=new ot({global:o,uSampler:n,uEnvironmentTexture:oe.source,uBrdfLutTexture:we.EMPTY.source,uBrdfLutSampler:a,uShadowMap:St.source,uShadowSampler:s,uOpaqueDepthTexture:wt,uOpaqueColorTexture:we.EMPTY.source,uMaterialStorage:vt.source,uRenderableStorage:P,uRenderableInstanceStorage:P,uBonePitStorage:e._bonePit.bufferResource,uMorphStorage:P,uGeometryStorage:P,uInstanceStorage:P});r=new yr(o,u,{opaqueColor:{group:u,slot:"uOpaqueColorTexture"},opaqueDepth:{group:u,slot:"uOpaqueDepthTexture"},shadowMap:{group:u,slot:"uShadowMap"}}),e._gpuData[t.uid]=r}return r}var Dr=class{static extension={type:[_.WebGPUSystem],name:"lighting3d"};_renderer;constructor(e){this._renderer=e}update(e,t){let r=e.passByBit[C.SHADOW];r?.beginFrame(e);let{_lightDataList:o,environment:n}=e;o.reset();let s=z(e,this._renderer).globalUniformGroup.uniforms,a=s.uGlobalLightParams;a[0]=0,a[1]=0,a[2]=0,n!==null&&!(n instanceof Q)&&jt(n,s.uHemisphereSky,s.uHemisphereGround,s.uHemisphereUp);for(let u=0;u<t.length;u++){let i=t[u];if(i._worldVisible){if(i.type==="ambient"){let c=i,l=c.color,d=c.intensity;Tt(a,0,l,d);continue}o.count>=32||(r?.prepareShadow(i,e),o.add(i))}}a[3]=o.count}};var Zr=`
  var<private> pos: array<vec2<f32>, 3> = array<vec2<f32>, 3>(
    vec2<f32>(-1.0, -1.0), vec2<f32>(-1.0, 3.0), vec2<f32>(3.0, -1.0));

  struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) texCoord: vec2<f32>,
  };

  @vertex
  fn vertexMain(@builtin(vertex_index) vertexIndex: u32) -> VertexOutput {
    var output: VertexOutput;
    output.texCoord = pos[vertexIndex] * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    output.position = vec4<f32>(pos[vertexIndex], 0.0, 1.0);
    return output;
  }

  @group(0) @binding(0) var imgSampler: sampler;
  @group(0) @binding(1) var img: texture_2d<f32>;

  @fragment
  fn fragmentMain(@location(0) texCoord: vec2<f32>) -> @location(0) vec4<f32> {
    return textureSample(img, imgSampler, texCoord);
  }
`,Gr=class{static extension={type:[_.WebGPUSystem],name:"mipChain3d"};_renderer;_shaderModule=null;_sampler=null;_pipelines=Object.create(null);_cache=Object.create(null);constructor(e){this._renderer=e}generate(e){if(e.mipLevelCount<=1)return;let t=this._renderer.gpu.device,r=this._renderer.encoder.commandEncoder,o=this._pipeline(t,e.format),{bindGroups:n,dstViews:s}=this._cache[e.uid]||this._buildCacheEntry(e);for(let a=0;a<s.length;a++){let u=r.beginRenderPass({colorAttachments:[{view:s[a],loadOp:"clear",storeOp:"store",clearValue:{r:0,g:0,b:0,a:0}}]});u.setPipeline(o),u.setBindGroup(0,n[a]),u.draw(3),u.end()}}_buildCacheEntry(e){let t=this._renderer.gpu.device,r=this._pipeline(t,e.format),o=this._renderer.texture.getGpuSource(e),n=[],s=[],a=r.getBindGroupLayout(0);for(let i=1;i<e.mipLevelCount;i++)s.push(o.createView({baseMipLevel:i,mipLevelCount:1,dimension:"2d"})),n.push(t.createBindGroup({layout:a,entries:[{binding:0,resource:this._sampler},{binding:1,resource:o.createView({baseMipLevel:i-1,mipLevelCount:1,dimension:"2d"})}]}));let u={bindGroups:n,dstViews:s};return this._cache[e.uid]=u,u}_pipeline(e,t){let r=this._pipelines[t];if(r)return r;this._shaderModule||=e.createShaderModule({code:Zr}),this._sampler||=e.createSampler({minFilter:"linear"});let o=e.createRenderPipeline({layout:"auto",vertex:{module:this._shaderModule,entryPoint:"vertexMain"},fragment:{module:this._shaderModule,entryPoint:"fragmentMain",targets:[{format:t}]}});return this._pipelines[t]=o,o}destroy(){this._shaderModule=null,this._sampler=null,this._pipelines=Object.create(null),this._cache=Object.create(null)}};function Cr(e){let t=e?8:4;return{name:e?"morphTargetNormal":"morphTarget",structs:{GeometryData:V},bindings:{global:{uMorphStorage:"storage<f32>",uGeometryStorage:"storage<GeometryData>"}},gpu:{vertex:{input:`
        if (renderable.morphWeightIndex != 0u) {
          let geometryData = uGeometryStorage[renderable.geometryDataIndex];
          let vidLocal = vid - geometryData.baseVertex;
          let morphDeltaBase = geometryData.morphDeltaBase + vidLocal * geometryData.morphTargetCount * ${t}u;
          var morphedPosition = position.xyz;${e?`
          var morphedNormal = normal;`:""}
          for (var morphIndex = 0u; morphIndex < geometryData.morphTargetCount; morphIndex = morphIndex + 1u) {
            let weight = uMorphStorage[renderable.morphWeightIndex + morphIndex];
            if (weight != 0.0) {
              let deltaOffset = morphDeltaBase + morphIndex * ${t}u;
              morphedPosition += vec3<f32>(
                uMorphStorage[deltaOffset],
                uMorphStorage[deltaOffset + 1u],
                uMorphStorage[deltaOffset + 2u],
              ) * weight;${e?`
              morphedNormal += vec3<f32>(
                uMorphStorage[deltaOffset + 4u],
                uMorphStorage[deltaOffset + 5u],
                uMorphStorage[deltaOffset + 6u],
              ) * weight;`:""}
            }
          }
          position = vec4<f32>(morphedPosition, position.w);${e?`
          normal = normalize(morphedNormal);`:""}
        }
      `}}}}var Me=Cr(!1),Ie=Cr(!0);function le(e){return Number.isInteger(e)?`${e}.0`:`${e}`}function Qr(e){let t=e.some(([o,n])=>o!==0||n!==0),r=[];return t&&r.push("      let texel = 1.0 / sp.z;"),e.forEach(([o,n],s)=>{let a=o===0&&n===0?"uv":`uv + vec2<f32>(${le(o)}, ${le(n)}) * texel`;r.push(`      ${s===0?"var s = ":"s += "}textureSampleCompareLevel(uShadowMap, uShadowSampler, ${a}, idx, d);`)}),r.push(e.length===1?"      return s;":`      return s / ${le(e.length)};`),r.join(`
`)}function Re(e){return{name:`shadow:${e}`,bindings:{global:{uShadowMap:"texture_depth_2d_array",uShadowSampler:"sampler_comparison",uShadowData:`array<vec4<f32>, ${ne*6}>`}},gpu:{header:`
    fn sampleShadowAtIndex(
      idx: i32,
      worldPos: vec3<f32>,
      normal: vec3<f32>,
      NdotL: f32,
    ) -> f32 {
      let slot = idx * 6;
      let lightSpaceMatrix = mat4x4<f32>(
        global.uShadowData[slot],
        global.uShadowData[slot + 1],
        global.uShadowData[slot + 2],
        global.uShadowData[slot + 3],
      );
      let sp = global.uShadowData[slot + 4];

      let biasedPos = worldPos + normal * (sp.y * (1.0 - NdotL));
      let lsp = lightSpaceMatrix * vec4<f32>(biasedPos, 1.0);
      let proj = lsp.xyz / lsp.w;

      let uv = proj.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);

      if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || proj.z < 0.0 || proj.z > 1.0) {
        return 1.0;
      }

      let d = proj.z - sp.x;

${Qr(sr[e])}
    }

    fn calculateShadow(
      shadowDataIndex: f32,
      cascadeCount: f32,
      worldPos: vec3<f32>,
      normal: vec3<f32>,
      NdotL: f32
    ) -> f32 {
      let baseIndex = i32(shadowDataIndex);

      if (baseIndex == -1) {
        return 1.0;
      }

      let last = i32(cascadeCount) - 1;

      if (last < 1) {
        return sampleShadowAtIndex(baseIndex, worldPos, normal, NdotL);
      }

      let viewDepth = -(camera.uViewMatrix * vec4<f32>(worldPos, 1.0)).z;
      let splits = global.uShadowData[baseIndex * 6 + 5].xyz;

      let crossed = step(splits, vec3<f32>(viewDepth));
      let cascadeIndex = i32(min(dot(crossed, vec3<f32>(1.0)), f32(last)));

      let shadow = sampleShadowAtIndex(baseIndex + cascadeIndex, worldPos, normal, NdotL);

      if (cascadeIndex == last) {
        return shadow;
      }

      let hot = vec3<f32>(f32(cascadeIndex == 0), f32(cascadeIndex == 1), f32(cascadeIndex == 2));
      let splitFar = dot(splits, hot);
      let splitNear = dot(splits, vec3<f32>(hot.y, hot.z, 0.0));

      let band = max((splitFar - splitNear) * ${le(Nt)}, 1e-4);
      let blend = saturate((viewDepth - splitFar + band) / band);

      if (blend <= 0.0) {
        return shadow;
      }

      let next = sampleShadowAtIndex(baseIndex + cascadeIndex + 1, worldPos, normal, NdotL);

      return mix(shadow, next, blend);
    }
  `}}}var $e={hard:Re("hard"),pcf:Re("pcf"),"pcf-high":Re("pcf-high")};var H={name:"skinning",attributes:{aJoints:"uint8x4",aWeights:"float32x4"},structs:{BoneMatrix:N},bindings:{global:{uBonePitStorage:"storage<BoneMatrix>"}},gpu:{vertex:{header:`
        fn getBoneRows(idx: u32, bonePitIndex: u32) -> mat3x4<f32> {
            return uBonePitStorage[(bonePitIndex) + idx].rows;
        }
      `,input:`
        var skinRows =
            getBoneRows(input.aJoints.x, renderable.bonePitIndex) * input.aWeights.x +
            getBoneRows(input.aJoints.y, renderable.bonePitIndex) * input.aWeights.y +
            getBoneRows(input.aJoints.z, renderable.bonePitIndex) * input.aWeights.z +
            getBoneRows(input.aJoints.w, renderable.bonePitIndex) * input.aWeights.w;

        position = vec4<f32>(dot(skinRows[0], position), dot(skinRows[1], position), dot(skinRows[2], position), position.w);
        normal = vec3<f32>(dot(skinRows[0].xyz, normal), dot(skinRows[1].xyz, normal), dot(skinRows[2].xyz, normal));
        tangent = vec3<f32>(dot(skinRows[0].xyz, tangent), dot(skinRows[1].xyz, tangent), dot(skinRows[2].xyz, tangent));
      `}}};function eo(e,t){if(e.type==="mat2x2<f32>")return`mat2x2<f32>(bitcast<vec2<f32>>(${t}.xy), bitcast<vec2<f32>>(${t}.zw))`;let r=`${t}${e.swizzle}`;return e.scalar==="u32"?r:`bitcast<${e.type}>(${r})`}function q(e){let t=[];t.push(`fn ${e.name}(index: u32) -> ${e.struct} {`),t.push(`  let base = ${e.base};`),t.push(`  var m: ${e.struct};`);for(let[r,o]of mr(e.fields,e.read)){t.push(`  let t${r} = ${e.load(`base + ${r}`)};`);for(let n of o)t.push(`  m.${n.name} = ${eo(n,`t${r}`)};`)}return t.push("  return m;"),t.push("}"),t.join(`
`)}function to(e){let{layout:t,loaded:r,varyings:o}=e,n={},s=["let instance = getInstance(inst.id);"],a=["var instance: Instance;"];for(let u of o){let i=t.struct[u],c=pr(u),l=i==="vec4<u32>"?`instance.${u}`:`bitcast<vec4<u32>>(instance.${u})`,d=i==="vec4<u32>"?`input.${c}`:`bitcast<${i}>(input.${c})`;n[c]="vec4<u32>",s.push(`output.${c} = ${l};`),a.push(`instance.${u} = ${d};`)}return{name:`instanceAccess:${t.key}`,interStage:n,bindings:{global:{uInstanceStorage:{type:"storage<vec4<u32>>",visibility:"vertex"}}},gpu:{vertex:{header:q({name:"getInstance",struct:"Instance",fields:t.struct,read:r,base:`index * ${t.stride/4}u`,load:u=>`uInstanceStorage[${u}]`}),storeAccess:s.join(`
  `)},fragment:o.length?{storeAccess:a.join(`
  `)}:void 0}}}var Le={collectData(e){if(!ce(e.bits))return;let t=fr(e.bits,"gpu",e.instanceLayout,e.template);e.bits=[...e.bits,to(t)]}};var ro={float32:"f32",float32x2:"vec2<f32>",float32x3:"vec3<f32>",float32x4:"vec4<f32>",sint32:"i32",sint32x2:"vec2<i32>",sint32x3:"vec3<i32>",sint32x4:"vec4<i32>",uint32:"u32",uint32x2:"vec2<u32>",uint32x3:"vec3<u32>",uint32x4:"vec4<u32>",float16x2:"vec2<f32>",float16x4:"vec4<f32>",unorm8x2:"vec2<f32>",unorm8x4:"vec4<f32>",snorm8x2:"vec2<f32>",snorm8x4:"vec4<f32>",uint8x2:"vec2<u32>",uint8x4:"vec4<u32>",sint8x2:"vec2<i32>",sint8x4:"vec4<i32>",unorm16x2:"vec2<f32>",unorm16x4:"vec4<f32>",snorm16x2:"vec2<f32>",snorm16x4:"vec4<f32>",uint16x2:"vec2<u32>",uint16x4:"vec4<u32>",sint16x2:"vec2<i32>",sint16x4:"vec4<i32>"};function oo(e){let t=ro[e];return t||(B(`[compileAttributesWgsl] Unknown vertex format: "${e}"`),"vec4<f32>")}function no(e){let t=Object.keys(e);if(t.length===0)return"";let r=[];r.push("struct VertexInput {");let o=0;for(let n of t){let s=oo(e[n]);r.push(`  @location(${o++}) ${n}: ${s},`)}return r.push("}"),r.join(`
`)}var Oe={collectData(e){e.data.attributes=dr(e.bits)},injectCode(e){return{header:no(e.data.attributes)}}};function ao(e){return{groupIndex:e,bindingIndex:0,resources:Object.create(null),storages:Object.create(null),uniformBuffers:Object.create(null),uniformGroups:Object.create(null)}}function Ee(e,t,r){B(`[collectBindings] Binding "${e}" redefined with different type: "${r}" \u2192 "${t}". Keeping original.`)}function io(e,t,r){B(`[collectBindings] Bit "${e}" binding "${t}" has invalid storage type: "${r}". Expected format: storage<StructName>`)}function so(e,t,r){B(`[collectBindings] Bit "${e}" binding "${t}" has invalid uniform buffer type: "${r}". Expected format: uniform<StructName>`)}function Pr(e,t){let r=Object.create(null);ee(t).forEach(({name:n},s)=>{r[n]=ao(s)});let o=Object.create(null);for(let n of e)if(n.structs)for(let[s,a]of Object.entries(n.structs))s in o||(o[s]=a);for(let n of e)if(n.bindings)for(let[s,a]of Object.entries(n.bindings)){if(!a)continue;let u=s in r;for(let{name:i,spec:c,uniformGroup:l}of te(a,s)){let d=dt(c);if(ft.has(d)){if(u){let m=r[s].resources;i in m?m[i]!==d&&Ee(i,d,m[i]):m[i]=d}}else if(mt(d)){if(u){let m=gt(d);if(!m){io(n.name,i,d);continue}let p=r[s].storages;i in p||(p[i]=m)}}else if(ht(d)){if(u){let m=bt(d);if(!m){so(n.name,i,d);continue}let p=r[s].uniformBuffers;i in p?p[i]!==m&&Ee(i,m,p[i]):(p[i]=m,o[m]??={})}}else{let m=u?l:s,p=re(m);p in o||(o[p]={});let f=o[p];f[i]&&f[i]!==d?Ee(i,d,f[i]):f[i]=d,u&&(r[s].uniformGroups[m]=!0)}}}return{structs:o,bindGroups:r}}function Tr(e){let{bindGroups:t}=e,r=Object.create(null);for(let o in t){let n=t[o],s=[],a=n.bindingIndex;n.uniformGroups[o]&&s.push({name:o,binding:a++,kind:"uniform",type:re(o)});for(let u in n.resources)s.push({name:u,binding:a++,kind:"resource",type:n.resources[u]});for(let u in n.storages)s.push({name:u,binding:a++,kind:"storage",type:n.storages[u]});for(let u in n.uniformBuffers)s.push({name:u,binding:a++,kind:"uniform",type:n.uniformBuffers[u]});for(let u in n.uniformGroups)u!==o&&s.push({name:u,binding:a++,kind:"uniform",type:re(u)});r[o]={groupIndex:n.groupIndex,entries:s}}return r}function Mr(e){let{structs:t,bindGroups:r}=e;for(let s in r){let{uniformBuffers:a}=r[s];for(let u in a){let i=a[u];if(Object.keys(t[i]??{}).length===0)throw new Error(`[emitBindingsWgsl] Binding "${u}" is "uniform<${i}>", but no bit declares fields for a "${i}" struct.`)}}let o=[];for(let s in t){let a=t[s];o.push(`struct ${s} {`);for(let[u,i]of Object.entries(a))o.push(`  ${u}: ${i},`);o.push("}")}let n=Tr(e);for(let s in n){let{groupIndex:a,entries:u}=n[s];for(let i of u){let c=`@group(${a}) @binding(${i.binding})`;i.kind==="uniform"?o.push(`${c} var<uniform> ${i.name}: ${i.type};`):i.kind==="resource"?o.push(`${c} var ${i.name}: ${i.type};`):o.push(`${c} var<storage, read> ${i.name}: array<${i.type}>;`)}}return o.join(`
`)}var Ae={collectData(e){e.data.bindings=Pr(e.bits,e.template),e.data.structs=e.data.bindings.structs},injectCode(e){return{header:Mr(e.data.bindings)}}};var uo="{{fragmentWriteOutputs}}";function co(e,t){let r=["struct Outputs {"];for(let o in e)r.push(`  ${o}: ${e[o]},`);r.push("}","","struct FragmentOutput {");for(let o=0;o<t.length;o++)e[t[o]]&&r.push(`  @location(${o}) ${t[o]}: ${e[t[o]]},`);return r.push("}"),r.join(`
`)}var Fe={collectData(e){e.templateString.includes(uo)&&(e.data.outputs=st(e.bits))},injectCode(e){let t=e.data.outputs;if(!t)return{};let r=e.outputLocations;return{header:co(t,r),fragmentDeclareOutputs:"var outputs: Outputs;",fragmentWriteOutputs:`return FragmentOutput(${r.filter(o=>t[o]).map(o=>`outputs.${o}`).join(", ")});`}}};function lo(e){return e.charAt(0).toUpperCase()+e.slice(1)}function R(e,t){return`${e}${lo(t)}`}function po(e){let t=ue(e);for(let r of t)if(!(r==="header"||r==="textureGetters"||r.startsWith("vertex")||r.startsWith("fragment"))){let o=R("vertex",r),n=R("fragment",r);B(`[compileShader] Template slot {{${r}}} is not prefixed with "vertex" or "fragment". Did you mean {{${o}}} or {{${n}}}?`)}}var Ve={collectData(e){po(e.templateString),e.data.headers=e.bits.map(t=>t.gpu?.header).filter(t=>!!t?.trim())},injectCode(e){return{header:e.data.headers.join(`

`)}}};var fo=new Set(["position","frontFacing","sampleIndex","sampleMask"]);function Ir(e){return e==="i32"||e==="u32"||e.includes("<i32>")||e.includes("<u32>")}function mo(e,t,r){B(`[compileInterStageWgsl] Inter-stage variable "${e}" redefined with different type: "${r}" \u2192 "${t}". Keeping original.`)}function go(e){let t=Object.create(null);for(let r of e)if(r.interStage)for(let[o,n]of Object.entries(r.interStage))fo.has(o)||(o in t?t[o]!==n&&mo(o,n,t[o]):t[o]=n);return t}function ho(e){let t=[],r=Object.keys(e);t.push("struct VertexOutput {"),t.push("  @builtin(position) position: vec4<f32>,");let o=0;for(let n of r){let s=e[n],a=Ir(s)?" @interpolate(flat)":"";t.push(`  @location(${o++})${a} ${n}: ${s},`)}t.push("}"),t.push(""),t.push("struct FragmentInput {"),t.push("  @builtin(position) position: vec4<f32>,"),t.push("  @builtin(front_facing) frontFacing: bool,"),o=0;for(let n of r){let s=e[n],a=Ir(s)?" @interpolate(flat)":"";t.push(`  @location(${o++})${a} ${n}: ${s},`)}return t.push("}"),t.join(`
`)}var Ne={collectData(e){e.data.interStage=go(e.bits)},injectCode(e){return{header:ho(e.data.interStage)}}};var Ue={collectData(e){e.data.overrides=gr(e.bits)},injectCode(e){return{header:hr(e.data.overrides)}}};var bo=/\{\{(.*?)\}\}/g;function xo(e){let t=new Set;for(let r of e)if(r)for(let o of r.matchAll(bo))t.add(o[1]);return t}function vo(e,t){let r=ue(e),o=xo(Object.values(t));for(let[n,s]of Object.entries(t))s&&/\S/.test(s)&&!r.has(n)&&!o.has(n)&&B(`[compileShader] Generated code for slot {{${n}}} but template doesn't have it. Slot names are prefixed with stage: vertex.input \u2192 {{vertexInput}}, fragment.end \u2192 {{fragmentEnd}}.`)}var ze={collectData(e){e.data.vertexSlots=Pe(e.bits,"gpu","vertex"),e.data.fragmentSlots=Pe(e.bits,"gpu","fragment")},injectCode(e){let t={};for(let[r,o]of Object.entries(e.data.vertexSlots))t[R("vertex",r)]=o.join(`
`);for(let[r,o]of Object.entries(e.data.fragmentSlots))t[R("fragment",r)]=o.join(`
`);return vo(e.templateString,t),t}};function So(e,t){let r=tt(e),o=rt(r),n=Object.create(null);for(let s of t)if(s.bindings){for(let[a,u]of Object.entries(s.bindings))if(u)for(let{name:i,spec:c}of te(u,a))i in n||(n[i]=pt(c))}for(let s of r.groups){let a=n[s.name];if(!a||a==="both")continue;let u=o[s.group]?.find(i=>i.binding===s.binding);u&&(u.visibility=a==="vertex"?A.VERTEX:A.FRAGMENT)}return o}var wo=`diagnostic(off, derivative_uniformity);
`;function Y(e){let{bits:t,template:r,extraPlugins:o,instanceLayout:n,outputLocations:s=it}=e,a=[Le,Ue,Ae,Oe,Ne,Fe,Ve,ze],u=o?[...o,...a]:a,i={bits:xr(t),template:r,templateString:r.gpu,data:{},instanceLayout:n,outputLocations:s},c=`${wo}${br(i,u)}`;return{vertex:{source:c,entryPoint:"mainVertex"},fragment:{source:c,entryPoint:"mainFragment"},structs:i.data.structs||{},gpuLayout:So(c,i.bits),bits:i.bits}}function yo(e){return q({name:"getMaterial",struct:"Material",fields:e,base:"i32(index)",load:t=>`textureLoad(uMaterialStorage, ${yt(t)}, 0)`})}var je={injectCode(e){let t=e.data.structs?.Material;if(!t)return{};let r="var material = getMaterial(vMaterialIndex);";return{textureGetters:yo(t),vertexStoreAccess:r,fragmentStoreAccess:r}}};function Bo(e,t){let r=`uMaterialTexture${t}, uMaterialSampler${t}`;return[`fn ${e}Direct(uv: vec2<f32>) -> vec4<f32> {`,`  return textureSampleGrad(${r}, uv, vec2<f32>(0.0), vec2<f32>(0.0));`,"}",`fn ${e}(uv: vec2<f32>) -> vec4<f32> {`,`  return textureSample(${r}, uv);`,"}"]}function de(e){return{collectData(t){t.bits.some(r=>r.name.startsWith("materialBindings:"))||t.bits.unshift(er(t.bits,e))},injectCode(t){let r=0,o=[];for(let n of t.bits)if(n.textures)for(let s of n.textures){let a=`sample${s[0].toUpperCase()}${s.slice(1)}`;o.push(...Bo(a,r)),r++}return{textureGetters:o.join(`
`)}}}}var _o=new ut({}),Do=new nt({}),Rr={direct:[Te,de("direct")],merged:[Te,je,de("merged")]},Go=`


{{header}}
{{textureGetters}}
{{vertexHeader}}

@vertex
fn mainVertex(input: VertexInput,
  @builtin(instance_index) ii: u32,
  @builtin(vertex_index) vid: u32
) -> VertexOutput {
  var output: VertexOutput;

  var position: vec4<f32>;
  var normal = vec3<f32>(0.0, 0.0, 1.0);
  var tangent = vec3<f32>(0.0);
  var uv = vec2<f32>(0.0);
  
  let inst = uRenderableInstanceStorage[ii];
  let renderable = uRenderableStorage[inst.id];
  let vMaterialIndex = renderable.materialIndex;
  {{vertexStoreAccess}}

  let batchWorldMatrix = uRenderableStorage[0].transform;
  var modelMatrix = batchWorldMatrix * renderable.transform;

  {{vertexInput}}

  {{vertexBeforeTransform}}

  var worldPosition = modelMatrix * position;
  let modelMatrix3 = mat3x3<f32>(modelMatrix[0].xyz, modelMatrix[1].xyz, modelMatrix[2].xyz);

  let normalScale = 1.0 / vec3<f32>(
    dot(modelMatrix3[0], modelMatrix3[0]),
    dot(modelMatrix3[1], modelMatrix3[1]),
    dot(modelMatrix3[2], modelMatrix3[2])
  );
  var worldNormal = modelMatrix3 * (normal * normalScale);
  var clipPosition = camera.uViewProjectionMatrix * worldPosition;

  {{vertexAfterTransform}}

  {{vertexEnd}}

  output.position       = clipPosition;
  output.vPosition      = worldPosition.xyz;
  output.vNormal        = worldNormal;
  output.vUV            = uv;
  output.vMaterialIndex = renderable.materialIndex;

  return output;
}

@fragment
fn mainFragment(input: FragmentInput) -> FragmentOutput {
  {{fragmentDeclareOutputs}}
  var normal = normalize(input.vNormal);
  var albedo: vec3<f32> = vec3<f32>(1.0);
  var finalColor: vec3<f32>;
  var alpha: f32 = 1.0;

  let vMaterialIndex = input.vMaterialIndex;
  {{fragmentStoreAccess}}

  {{fragmentMaterial}}

  finalColor = albedo;

  {{fragmentLighting}}

  finalColor *= inputExposure(global.uExposure, global.uDisplayExposure);

  {{fragmentEnd}}

  outputs.color = vec4<f32>(finalColor * alpha, alpha);

  {{fragmentWriteOutputs}}
}
`,Co={name:"layout",overrideDefs:{HAS_UVS:{type:"u32",required:!0}},outputs:{color:"vec4<f32>"},interStage:{vNormal:"vec3<f32>",vUV:"vec2<f32>",vPosition:"vec3<f32>",vMaterialIndex:"u32"}},Po={bindGroups:[{name:"global",ubo:!0},"camera","batch"],gpu:Go},To=[[A.VERTEX,"vertex"],[A.FRAGMENT,"fragment"]];function Mo(e,t,r,o,n){let{maxSamplersPerShaderStage:s,maxSampledTexturesPerShaderStage:a}=r;for(let[u,i]of To){let c=0,l=0,d=0,m=0;for(let S=0;S<e.length;S++){let D=e[S];if(D)for(let G of D)G.visibility&u&&(G.texture&&(c++,S===t&&d++),G.sampler&&(l++,S===t&&m++))}let p=l>s;if(!p&&c<=a)continue;let f=`${l} samplers`,b=`${s} (maxSamplersPerShaderStage)`,w=`${c} sampled textures`,v=`${a} (maxSampledTexturesPerShaderStage)`,[x,g,y]=p?[f,b,`Sampled textures: ${c} of ${v}`]:[w,v,`Samplers: ${l} of ${b}`],h=Dt(n);throw new Error(`[MaterialSystemGpu] ${o.material.constructor.name}'s shader binds ${x} in the ${i} stage, but this device allows ${g}. ${y}. The engine's globals take ${l-m} samplers and ${c-d} sampled textures, and the material's ${h.length} texture slots take ${m} samplers and ${d} sampled textures: ${h.join(", ")}. Turn off a feature group or remove a texture slot.`)}}var $r=class{static extension={type:[_.WebGPUSystem],name:"material3d"};batcher=new Ot(this);_destroyed=!1;_renderer;_shaderCache=new Map;constructor(e){this._renderer=e}computeBatchKey(e,t){let r=e._passCache[t];return this._renderer.pipeline.getPipelineKey(e.geometry,r.shader.gpuProgram,r.state,r.topology,r.shader._overrides??Do)}compilePassShader(e,t){let r=Y({bits:[U,ae,...e],template:t});return Be(r.bits,t),F.from({gpu:r})}compileIsolatedShader(e,t,r){return F.from({gpu:Y({bits:e,template:t}),groups:r})}compileShader(e,t,r,o,n,s="direct"){let a=[],u="";(e.includeGlobal??!0)&&(a.push(U),u+=`${U.name}|`),(e.includeCamera??!0)&&(a.push(ae),u+=`${ae.name}|`),a.push(...e.bitsGpu),u+=e.keyGpu;let i=ar(t.geometry.attributes.aPosition.format);ye(i),a.push(i),u+=`|${i.name}`,t._morph&&(t.geometry.hasMorphNormals?(a.push(Ie),u+="|morphN"):(a.push(Me),u+="|morph")),t.skeleton&&(ye(H),a.push(H),u+=`|${H.name}`),r.instanceStoreBuffer&&ce(a)&&(u+=`|inst:${r.instanceStoreBuffer.layout.key}`),u+=`|${s}`;let c=this._shaderCache.get(u);if(!c){let l=Y({bits:a,template:e.template,extraPlugins:o,instanceLayout:r.instanceStoreBuffer?.layout,outputLocations:e.outputLocations});Be(l.bits,e.template),Mo(l.gpuLayout,ee(e.template).findIndex(d=>d.name==="batch"),this._renderer.gpu.device.limits,t,l.bits),c={shader:F.from({gpu:l,overrides:e.overrides}),layout:Bt(l.bits)},this._shaderCache.set(u,c)}return n&&(Gt(c.layout,t.material),_t(c.layout,t.material)),c.shader}ensureMaterial(e,t,r){let o=e.material;this._renderer.renderPipes.view3d.materialStoreBuffer.register(o);let n=this.compileShader(this._materialDescriptor(e,r),e,t,Rr.direct,!0),s=o._passBit&C.MATERIAL_PASS_MASK,a=o._passes[s],u=a&&a.state||o.state,i=a&&a.topology||o.topology||e.geometry.topology,c=e._passCache[s];return c?(c.shader=n,c.mergedShader=null,c.state=u,c.topology=i,c.lastGeometryUid=-1):e._passCache[s]=new ct(n,u,i),n}ensureMergedShader(e,t,r){let o=e._passCache[e.material._passBit&C.MATERIAL_PASS_MASK];if(o.mergedShader)return o.mergedShader;let n=this._materialDescriptor(e,r);return o.mergedShader=this.compileShader(n,e,t,Rr.merged,!0,"merged"),o.mergedShader}_materialDescriptor(e,t){let r=e.geometry,o=e.material,n=o.fog?t._fogBit:null,s=t._toneMappingBit,a=!!r.attributes.aColor&&o.vertexColors,u=Jt(o,s,!!n||a),i=o.getPrimaryDescriptor(t),c=[U,Co,u];r.attributes.aNormal&&c.push(rr),r.attributes.aUV&&c.push(cr(r.attributes.aUV.format)),o.doubleSided&&c.push(Zt),o.flatShading&&c.push(Qt);let l=o.textures.normal;l&&l!==xt&&r.attributes.aUV&&c.push(r.attributes.aTangent?ur:or),a&&c.push(lr);let d=e.material.lit;e.billboardMode!=="none"&&c.push(tr(e.billboardMode,d));let m=!!r.attributes.aTangent;for(let b=0;b<i.bitsGpu.length;b++){let w=i.bitsGpu[b];c.push(m?Mt(w):w)}o.alphaMode==="opaque"&&c.push(Kt),n&&c.push(n),u!==Xt&&s&&c.push(o._skipsToneCurve?Wt:s),d&&c.push(e.receiveShadow&&t._hasShadows?$e[t.shadowFilter]:nr,Rt(s!==null));let p=t.passByBit[o._passBit&C.MATERIAL_PASS_MASK],f=lt(c,p,!!i.template);return _o.update({bitsGpu:c,template:i.template??Po,overrides:{HAS_UVS:r.attributes.aUV?1:0,...i.overrides},outputLocations:f,includeGlobal:!1})}destroy(){if(!this._destroyed){this._destroyed=!0;for(let{shader:e}of this._shaderCache.values())e.destroy();this._shaderCache=null}}};var Lr=new Float32Array(24),Io=4e3;function K(e,t,r,o,n){if(n.lastVisibilityDirtyId!==r._visibilityDirtyId){if(n.lastVisibilityDirtyId=r._visibilityDirtyId,n.direct||t.view.count<4e3){$(t,r,null,n);return}e.dispatch(n.indirectDrawData.drawCallsBuffer,t.gpuData.instanceBuffer.buffer,n.survivors.buffer,r.storeBuffer.buffer,o,Lr,t.commandList.count,t.view.count)}}function $(e,t,r,o){let n=e.gpuData.instanceBuffer.data,s=o.survivors,a=o.indirectDrawData,u=s.data,i=a.drawCalls,c=e.commandList.count,l=e.view.count,d=t.storeBuffer.visible;r!==null&&t._ensureSpheres();let m=t.storeBuffer.boundingSpheres,p=r!==null,f=p?I(r,t.storeBuffer.data):Lr,b=f[0],w=f[1],v=f[2],x=f[3],g=f[4],y=f[5],h=f[6],S=f[7],D=f[8],G=f[9],X=f[10],ge=f[11],Ar=f[12],Fr=f[13],Vr=f[14],Nr=f[15],Ur=f[16],zr=f[17],jr=f[18],kr=f[19],Wr=f[20],Hr=f[21],qr=f[22],Yr=f[23],Ke=!1;for(let T=0;T<c;T++){let he=i[T*5+4],Kr=T+1<c?i[(T+1)*5+4]:l,Xe=he;for(let be=he;be<Kr;be++){let xe=n[be];if(d[xe]!==0){if(p){let J=xe*4,M=m[J+3];if(M>=0){let L=m[J],O=m[J+1],E=m[J+2];if(b*L+w*O+v*E+x<-M||g*L+y*O+h*E+S<-M||D*L+G*O+X*E+ge<-M||Ar*L+Fr*O+Vr*E+Nr<-M||Ur*L+zr*O+jr*E+kr<-M||Wr*L+Hr*O+qr*E+Yr<-M)continue}}u[Xe++]=xe}}let Je=Xe-he;i[T*5+1]!==Je&&(i[T*5+1]=Je,Ke=!0)}Ke&&o.countsDirtyId++,s.upload(l),o.direct||a.upload(c)}function ke(e){let{pipe:t,bit:r,bindsMaterial:o,session:n,useBundles:s,sortBatch:a}=e;if(!s)return;let{view3d:u}=n,i=t.renderer.material3d.batcher,c=_e(e.camera??u.camera).position;for(let l of u._meshBatches){if(!l.renderData._worldVisible)continue;let d=l.drawLists[r];if(!d)continue;let m=d.view;if(m.count===0||!(a?d.isDrawStale():d.nextBuild(u._updateTick)))continue;a&&a(m,l,c);let p=d.gpuData;p.instanceBuffer.populateIds(m),i.render({renderables:m,globalBindGroup:n.globalBindGroup,commandList:d.commandList,drawData:d.drawData,passBit:r,bindsMaterial:o,batch:l,view3d:u}),p.instanceBuffer.upload(m.count)}}function We(e){let{pipe:t,bit:r,cullResults:o,session:n,useBundles:s}=e;if(!s)return;let{view3d:a}=n,u=W("forward"),i=t.geometryDataStoreBuffer.buffer,c=(e.camera??a.camera).cullFrustum.planesData;o.removeDetached(a);for(let l of a._meshBatches){if(!l.renderData._worldVisible)continue;let d=l.drawLists[r];if(!d||d.view.count===0)continue;d.claimDrawBuilt();let m=d.view.count<=u,p=o.ensure(l);p.sync(d,m);let f=k(l.cull,!m);if(f==="off"){K(t.renderer.compute3d,d,l,i,p);continue}if(f==="cpu"){$(d,l,c,p);continue}let b=I(c,l.storeBuffer.data);t.renderer.compute3d.dispatch(p.indirectDrawData.drawCallsBuffer,d.gpuData.instanceBuffer.buffer,p.survivors.buffer,l.storeBuffer.buffer,i,b,d.commandList.count,d.view.count)}}function He(e){let{pipe:t,bit:r,bindsMaterial:o,cullResults:n,session:s,useBundles:a,sortBatch:u}=e,{view3d:i}=s,c=t.renderer.encoder,l=t.renderer.material3d.batcher,d=t.renderer.gc.now,m=e.camera??i.camera,p=_e(m),f=m.cullFrustum.planesData,b=t.geometryDataStoreBuffer.buffer,w=W("forward");a||n.removeDetached(i);let v=0;for(let x of i._meshBatches){if(!x.renderData._worldVisible)continue;let g=x.drawLists[r];if(!g)continue;let y=g.view;if(y.count===0){if(g.claimDrawEmpty(),a){let S=n.get(x);S&&(S.bundle=null,S.claimBundleRecorded(g,p.bindGroup))}continue}let h=n.ensure(x);if(a&&h.direct&&x.cull!=="off"){h.bundle=null,pe(s,x,h),g.claimDrawBuilt(),g.commandList.replayDirect(c,h.indirectDrawData,p);continue}if(a){let S=h.bundle;(!S||h.isBundleStale(g,p.bindGroup)||!c.isBundleValid(S))&&(pe(s,x,h),c.beginBundle(`view3d pass ${r} batch ${x.uid}`),h.direct?g.commandList.replayDirect(c,h.indirectDrawData,p):g.commandList.replay(c,t.renderer.buffer,h.indirectDrawData,p,0,g.commandList.bodyCount),h.bundle=c.endBundle(),h.claimBundleRecorded(g,p.bindGroup))}else{let S=!0;u?(u(y,x,p.position),S=g.isDrawStale()||g.isOrderStale()):g.nextBuild(i._updateTick,!0);let D=g.gpuData;S&&(D.instanceBuffer.populateIds(y),l.render({renderables:y,globalBindGroup:s.globalBindGroup,commandList:g.commandList,drawData:g.drawData,passBit:r,bindsMaterial:o,batch:x,view3d:i}),D.instanceBuffer.upload(y.count));let G=y.count<=w;h.sync(g,G),pe(s,x,h);let X=k(x.cull,!u&&!G);if(X==="gpu"){let ge=I(f,x.storeBuffer.data);t.renderer.compute3d.dispatch(h.indirectDrawData.drawCallsBuffer,D.instanceBuffer.buffer,h.survivors.buffer,x.storeBuffer.buffer,b,ge,g.commandList.count,g.view.count)}else $(g,x,X==="cpu"?f:null,h)}if(g.claimDrawBuilt(),a){let S=g.commandList;S.touch(d),fe[v++]=h.bundle,!h.direct&&S.count>S.bodyCount&&(pe(s,x,h),S.replay(c,t.renderer.buffer,h.indirectDrawData,p,S.bodyCount))}else h.direct?g.commandList.replayDirect(c,h.indirectDrawData,p):g.commandList.replay(c,t.renderer.buffer,h.indirectDrawData,p)}v>0&&(c.executeBundle(fe),fe.length=0)}function pe(e,t,r){e.globalBindGroup.setResource(t.storeBuffer.bufferResource,"uRenderableStorage"),e.globalBindGroup.setResource(r.survivors.bufferResource,"uRenderableInstanceStorage"),e.globalBindGroup.setResource(t.instanceStoreBuffer?.bufferResource??P,"uInstanceStorage")}var fe=[];et.register({clear:()=>{fe.length=0}});var qe={name:"shadowGlobal",structs:{Renderable:ie,RenderableInstance:se,BoneMatrix:N,GeometryData:V},bindings:{global:{uRenderableStorage:{type:"storage<Renderable>",visibility:"vertex"},uRenderableInstanceStorage:{type:"storage<RenderableInstance>",visibility:"vertex"},uBonePitStorage:{type:"storage<BoneMatrix>",visibility:"vertex"},uMorphStorage:{type:"storage<f32>",visibility:"vertex"},uGeometryStorage:{type:"storage<GeometryData>",visibility:"vertex"}}}};var Ro={bindGroups:[{name:"global",ubo:!0},"camera","local"],gpu:`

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

  let renderable = uRenderableStorage[uRenderableInstanceStorage[ii].id];
  let batchWorldMatrix = uRenderableStorage[0].transform;

  var normal = vec3<f32>(0.0);
  var tangent = vec3<f32>(0.0);

  {{vertexInput}}

  let worldPosition = batchWorldMatrix * renderable.transform * position;
  let clipPosition = camera.uViewProjectionMatrix * worldPosition;

  output.position = clipPosition;

  {{vertexEnd}}

  return output;
}

@fragment
fn mainFragment(input: FragmentInput){
}
`},Ye=class extends qt{_bundleRun=[];constructor(e){let t=Ct();t.depthTest=!0,t.depthMask=!0,t.culling=!0,t.clockwiseFrontFace=!1,t.blend=!1,super({renderer:e.renderer,name:"shadow",description:"Renders shadow-casting scene geometry into each light shadow map.",bit:C.SHADOW,shadowMapHandle:e.shadowMapHandle,descriptor:{shaderDescriptor:{bitsGpu:[qe],template:Ro,includeGlobal:!1},state:t}})}_applyZRangeFix=!0;prepare(e){let{view3d:t,lights:r}=e;this._bindShadowSource(t,this.renderTarget.depthStencilTexture);let o=this.pipe.renderer.material3d.batcher,n=this.pipe.renderer.compute3d,s=this.pipe.geometryDataStoreBuffer.buffer;for(let a of t._meshBatches){if(!a.renderData._worldVisible)continue;let u=a.drawLists[this.bit];if(!u)continue;let i=u.gpuData,c=u.view;if(c.count===0){u.claimDrawEmpty();continue}u.nextBuild(t._updateTick)&&(u.claimDrawBuilt(),i.instanceBuffer.populateIds(c),o.render({renderables:c,globalBindGroup:e.globalBindGroup,commandList:u.commandList,drawData:u.drawData,passBit:this.bit,bindsMaterial:!1,batch:a,view3d:t}),i.instanceBuffer.upload(c.count))}for(let a=0;a<r.length;a++){let u=r[a],i=u._gpuShadowData;if(!i||(i.cullResults?.removeDetached(t),!De(u)))continue;let c=Ge(u),l=i.cascades,d=i.cullResults??=new kt,m=W("shadow");for(let p=0;p<c;p++){let f=l?.[p];if(!f||!f.needsRender)continue;let b=f.cameraData.frustum;for(let w of t._meshBatches){if(!w.renderData._worldVisible)continue;let v=w.drawLists[this.bit];if(!v||v.view.count===0)continue;if(p===0)for(let h=c;h<4;h++)d.remove(w,h);let x=v.view.count<=m,g=d.ensure(w,p);g.sync(v,x);let y=k(w.cull,!x);if(y==="off")K(n,v,w,s,g);else if(y==="cpu")$(v,w,b.planesData,g);else{let h=I(b.planesData,w.storeBuffer.data);n.dispatch(g.indirectDrawData.drawCallsBuffer,v.gpuData.instanceBuffer.buffer,g.survivors.buffer,w.storeBuffer.buffer,s,h,v.commandList.count,v.view.count)}}}}}render(e){let{view3d:t,lights:r}=e,o=this.pipe.renderer,n=o.encoder,s=o.pipeline;s.setColorMask(0);for(let a of r){if(!De(a))continue;let u=this.getShadowGPUData(a).cullResults;if(!u)continue;let i=Ge(a);for(let c=0;c<i;c++){let l=this._cascadeSlot(a,c);if(!l.needsRender)continue;let d=a._shadowDataIndex+c,m=l.cameraData.bindGroup;o.renderTarget.bind({target:this.renderTarget,clear:!0,layer:d}),o.ubo.updateUniformGroup(l.cameraData.uniformGroup),l.cameraData.uniformGroup.buffer.autoGarbageCollect=!1;for(let p of t._meshBatches){if(!p.renderData._worldVisible)continue;let f=p.drawLists[this.bit];if(!f||f.view.count===0)continue;let b=u.get(p,c);if(!b)continue;if(b.direct&&p.cull!=="off"){b.bundle=null,e.globalBindGroup.setResource(p.storeBuffer.bufferResource,"uRenderableStorage"),e.globalBindGroup.setResource(b.survivors.bufferResource,"uRenderableInstanceStorage"),f.commandList.replayDirect(n,b.indirectDrawData,l.cameraData);continue}let w=b.bundle;if(!w||b.isBundleStale(f,m)||!n.isBundleValid(w)){let{globalBindGroup:x}=e;x.setResource(p.storeBuffer.bufferResource,"uRenderableStorage"),x.setResource(b.survivors.bufferResource,"uRenderableInstanceStorage"),n.beginBundle(`shadow cascade ${c} batch ${p.uid}`),b.direct?f.commandList.replayDirect(n,b.indirectDrawData,l.cameraData):f.commandList.replay(n,o.buffer,b.indirectDrawData,l.cameraData,0,f.commandList.bodyCount),b.bundle=n.endBundle(),b.claimBundleRecorded(f,m)}let v=f.commandList;v.touch(o.gc.now),this._bundleRun.push(b.bundle),!b.direct&&v.count>v.bodyCount&&(e.globalBindGroup.setResource(p.storeBuffer.bufferResource,"uRenderableStorage"),e.globalBindGroup.setResource(b.survivors.bufferResource,"uRenderableInstanceStorage"),v.replay(n,o.buffer,b.indirectDrawData,l.cameraData,v.bodyCount))}this._bundleRun.length>0&&(n.executeBundle(this._bundleRun),this._bundleRun.length=0)}this._completeShadowUpdate(a)}s.setColorMask(15),e.activeTarget=null}};var $o=13421772,Or=new Qe,me=new Se,j={x:0,y:0},Er=class{static extension={type:[_.WebGPUPipes],name:"view3d"};renderer;_brdfLutTexture;_iblEnvironmentMap=new Map;_onEnvironmentDestroy=e=>{this._iblEnvironmentMap.get(e)?.source.unload(),this._iblEnvironmentMap.delete(e)};_viewport=new Se;_sortForwardByDistance=(e,t,r)=>{Yt(e,t.storeBuffer.data,r)};_forwardOptions={pipe:this,bit:0,bindsMaterial:!1,cullResults:null,camera:null,session:null,useBundles:!1,sortBatch:void 0};materialStoreBuffer;_morphStoreBuffer=new Ft;geometryDataStoreBuffer=new Et;atlasPool=Sr.from({rebaseIndices:!1});_managedViews;_destroyed=!1;_colorOutputDraw=null;constructor(e){this.renderer=e,this._managedViews=new vr(this.renderer),this.renderer.runners.contextChange.add(this)}contextChange(e){if(!e.device.features.has("indirect-first-instance"))throw new Error("@pixi/3d requires the WebGPU 'indirect-first-instance' feature (used by the batched indirect draw path).");this.materialStoreBuffer??=new At({alignment:this.renderer.limits.minUniformBufferOffsetAlignment,rendererType:this.renderer.type})}createShadowPass(e){return new Ye({renderer:this.renderer,shadowMapHandle:e.shadowMapHandle})}renderForward(e,t){He(this._fillForwardOptions(e,t,e.sort==="distance")),this._releaseForwardOptions()}prepareForward(e,t){if(!Ce(e))return;let r=this._fillForwardOptions(e,t,!1);ke(r),We(r),this._releaseForwardOptions()}_fillForwardOptions(e,t,r){let o=this._forwardOptions;return o.useBundles=Ce(e),o.bit=e.bit,o.bindsMaterial=e.bindsMaterial,o.cullResults=e.cullResults,o.camera=e.camera,o.session=t,o.sortBatch=r?this._sortForwardByDistance:void 0,o}_releaseForwardOptions(){this._forwardOptions.cullResults=null,this._forwardOptions.camera=null,this._forwardOptions.session=null}renderGeometry(e,t,r){this.renderer.encoder.draw({geometry:e,shader:t,state:r})}setViewport(e){this.renderer.encoder.setViewport(e)}_depthClearShader=null;_depthClearState=null;clearDepth(e){this._depthClearShader||this._buildDepthClear();let{encoder:t,pipeline:r}=this.renderer;r.setColorMask(0),t.draw({geometry:It(),shader:this._depthClearShader,state:this._depthClearState}),r.setColorMask(15)}_buildDepthClear(){let e=new at;e.depthTest=!1,e.depthMask=!0,e.culling=!1,e.blend=!1,this._depthClearState=e,this._depthClearShader=F.from({gpu:{vertex:{entryPoint:"mainVertex",source:`
            struct VertexOutput { @builtin(position) position: vec4<f32> };

            @vertex
            fn mainVertex(@location(0) aPosition: vec2<f32>) -> VertexOutput {
              var output: VertexOutput;
              output.position = vec4<f32>(aPosition, 1.0, 1.0);
              return output;
            }
          `},fragment:{entryPoint:"mainFragment",source:`
            @fragment
            fn mainFragment() -> @location(0) vec4<f32> {
              return vec4<f32>(0.0, 0.0, 0.0, 1.0);
            }
          `}}})}copyColor(e,t,r){let{target:o,viewport:n}=e;if(!o.colorTexture)return;this.renderer.renderTarget.finishRenderPass();let s=t.frame,a=t.source.resolution;j.x=Math.round(s.x*a),j.y=Math.round(s.y*a),this.renderer.renderTarget.copyToTexture(o,t,me.copyFrom(n),me,j),r.activeTarget=null}outputColor(e,t,r,o){e.target.colorTexture&&(this.renderer.renderTarget.finishRenderPass(),(this._colorOutputDraw??=new Ht(this.renderer)).draw(this,e,t,o),r.activeTarget=null)}generateMips(e,t){let r=t.view3d._graph.getTexture(e,t).source;this.renderer.renderTarget.finishRenderPass(),t.activeTarget=null,this.renderer.mipChain3d.generate(r)}resolveColor(){}copyDepth(e,t,r){let{target:o,viewport:n}=e;o.depthStencilTexture&&(this.renderer.renderTarget.finishRenderPass(),j.x=0,j.y=0,this.renderer.renderTarget.copyDepthTexture(o,t,me.copyFrom(n),me,j),r.activeTarget=null)}validateRenderable(){return!1}addRenderable(e,t){this.renderer.renderPipes.batch.break(t),t.add(e)}updateRenderable(){}execute(e){if(!e.isRenderable)return;let t=z(e,this.renderer),r=this.renderer.renderTarget.renderTarget;e._ensureInitialized(this.renderer,t,r.colorTexture.source.resolution),this._managedViews.track(e);let o=e.environment;o&&(this._brdfLutTexture||=zt({renderer:this.renderer}),t.globalBindGroup.setResource(this._brdfLutTexture.source,"uBrdfLutTexture"));let n=this._prefilteredEnvironment(o);t.globalBindGroup.getResource("uEnvironmentTexture")!==n&&(t.globalBindGroup.setResource(n,"uEnvironmentTexture"),e._invalidateBundleCaches());let s=e.lights;if(e._meshSlots.count===0&&e._meshBatches.length===1)return;let a={view3d:e,lights:s,defaultTarget:r,defaultFrontFaceInverted:!1,activeTarget:null,needsDepthClear:!0,viewport:this._viewport,activeViewport:this._viewport,globalBindGroup:t.globalBindGroup,renderer:this.renderer};wr(e,this,a)&&(t.globalBindGroup.setResource(this.materialStoreBuffer.texture.source,"uMaterialStorage"),t.globalBindGroup.setResource(e._bonePit.bufferResource,"uBonePitStorage"),t.globalBindGroup.setResource(this._morphStoreBuffer.bufferResource,"uMorphStorage"),t.globalBindGroup.setResource(this.geometryDataStoreBuffer.bufferResource,"uGeometryStorage"),this.materialStoreBuffer.update(),this.geometryDataStoreBuffer.update(),this.atlasPool.update(),Vt(this.atlasPool,this.materialStoreBuffer,t,this._morphStoreBuffer,this.geometryDataStoreBuffer)&&e._invalidateDrawCaches(),this.prepareView(a),e._graph.run(a))}destroy(){if(!this._destroyed){this._destroyed=!0,this._managedViews.destroy(),this._colorOutputDraw?.destroy(),this._colorOutputDraw=null,this._brdfLutTexture?.destroy(!0),this._brdfLutTexture=void 0;for(let[e,t]of this._iblEnvironmentMap)e.off("destroy",this._onEnvironmentDestroy),t.destroy(!0);this._iblEnvironmentMap=null,this.renderer.runners.contextChange.remove(this),this.materialStoreBuffer.destroy(),this.materialStoreBuffer=null,this._morphStoreBuffer.destroy(),this.geometryDataStoreBuffer.destroy(),this._depthClearShader?.destroy(),this._depthClearShader=null,this._depthClearState=null}}_prefilteredEnvironment(e){if(!(e instanceof Q)||e.source.destroyed)return oe.source;let t=this._iblEnvironmentMap.get(e.source);return t||(t=$t({renderer:this.renderer,sourceTexture:e}),this._iblEnvironmentMap.set(e.source,t),e.source.once("destroy",this._onEnvironmentDestroy)),t.source}prepareView(e){let{view3d:t,lights:r}=e;this.renderer.lighting3d.update(t,r),this._updateGlobalUniforms(t)}_updateGlobalUniforms(e){let{fog:t}=e,r=z(e,this.renderer).globalUniformGroup,o=r.uniforms;if(o.uTime=performance.now()/1e3,o.uExposure=e.exposure,o.uDisplayExposure=Math.pow(e.exposure,1/2.2),t){Or.setValue(t.color??$o),Pt(o.uFogColor,0,Or,e.exposure);let n=o.uFogParams;n[0]=t.near||0,n[1]=t.far||99999999,n[2]=t.density||0}r.update(),this.renderer.ubo.updateUniformGroup(r)}};Ze.add(_r,Dr,Gr,$r,Er);export{_r as ComputeSystemGpu,Io as GPU_VISIBILITY_MIN,Dr as LightingSystemGpu,$r as MaterialSystemGpu,Gr as MipChainSystemGpu,Ye as ShadowRenderPassGpu,Er as View3DPipeGpu,Tr as buildWgslBindingMap,Pr as collectBindings,Y as compileWgslSource,We as computeForwardBatchesGpu,de as createTexturesPluginGpu,Mr as emitBindingsWgsl,q as generateWgslStructAccessor,z as getGlobalGpuData,U as globalBitGpu,Le as instanceAccessPlugin,je as materialTextureAccessPlugin,Me as morphTargetBitGpu,Ie as morphTargetNormalBitGpu,R as prefixSlotName,ke as prepareForwardBatchesGpu,$ as produceCpuCompaction,K as produceVisibilityCompaction,He as renderForwardBatchesGpu,$e as shadowBitsGpu,qe as shadowGlobalBitGpu,H as skinningBitGpu,Oe as wgslAttributesPlugin,Ae as wgslBindingsPlugin,Fe as wgslFragmentOutputsPlugin,Ve as wgslHeadersPlugin,Ne as wgslInterStagePlugin,Ue as wgslOverridesPlugin,ze as wgslStageSlotsPlugin};
