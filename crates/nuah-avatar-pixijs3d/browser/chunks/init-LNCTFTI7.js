import{a as ut,b as $t,c as It,d as Vt}from"./chunk-OGFVWCIH.js";import{$ as P,Aa as at,Cb as Ft,D as We,Db as Y,E as C,Eb as Nt,Fa as it,Fb as kt,Gb as Ut,Hb as jt,Ib as Wt,Jb as zt,Ka as nt,Kb as K,La as st,Lb as Ht,Ma as lt,Mb as Yt,Nb as ne,Oa as ct,Ob as Kt,P as Ve,Pb as qt,R as ze,Ra as mt,Rb as Jt,S as ie,Sa as dt,Sb as se,Ta as pt,Tb as Xt,U as He,Ua as ft,Ub as Qt,Vb as Zt,W as Ye,Wa as z,Wb as er,X as Ke,Xa as ht,Xb as tr,Y as qe,Ya as gt,Za as xt,_ as V,aa as Je,bb as bt,cb as St,fb as vt,g as W,gb as Tt,hb as wt,ia as B,j as Re,jb as yt,kb as _t,la as Xe,lb as Gt,ma as Qe,mb as H,nb as Bt,oa as Ze,ob as Dt,pa as et,pb as Mt,qb as Pt,ra as tt,rb as Ct,s as Fe,sa as rt,sb as Lt,t as re,tb as Ot,u as oe,ub as At,v as Ne,vb as Et,w as ke,wb as Rt,x as Ue,y as je,ya as ot,z as ae}from"./chunk-V7GFN4T4.js";import"./chunk-K2WRZXG3.js";import"./chunk-OWYIAMQ3.js";import"./chunk-HDLRHFKP.js";import"./chunk-CPNFRVTI.js";import"./chunk-BQR4HUIC.js";import"./chunk-ASWCNHML.js";import{b as te}from"./chunk-UCOUIP2Z.js";import{w as Ee}from"./chunk-CYUNBYWR.js";import"./chunk-CN4AE5E7.js";import"./chunk-TMRHNRD3.js";import"./chunk-D54TM2C4.js";import"./chunk-CBINZJWX.js";import"./chunk-2HENXSLV.js";import"./chunk-TWX5D7CF.js";import{A as Oe,J as O,U as Ae,X as j,a as L,b as Ie,g as T,i as Ce,t as Le}from"./chunk-KJG2OYBJ.js";import"./chunk-Y6SLVHK3.js";var A={name:"globalGl",structs:{Light:Ft,ShadowData:Y},bindings:{global:{uGlobalLightParams:"vec4<f32>",uTime:"f32",uFogColor:"vec3<f32>",uDisplayExposure:"f32",uFogParams:"vec3<f32>",uExposure:"f32",uHemisphereSky:"vec3<f32>",uHemisphereGround:"vec3<f32>",uHemisphereUp:"vec3<f32>",uEnvironmentMaxMipLevel:"f32",uLightData:"array<vec4<f32>, 128>",uShadowData:`array<vec4<f32>, ${z*6}>`,uEnvironmentTexture:"texture_cube<f32>",uBrdfLutTexture:"texture_2d<f32>",uMaterialStorage:"texture_2d<u32>",uShadowMap:"texture_depth_2d_array",uBonePitTexture:"texture_2d<f32>",uOpaqueDepthTexture:"texture_2d<f32>",uOpaqueColorTexture:"texture_2d<f32>",uMorphTexture:"texture_2d<f32>",uGeometryTexture:"texture_2d<u32>"}},gl:{header:`
const float LIGHT_DIRECTIONAL = 0.0;
const float LIGHT_POINT = 1.0;
const float LIGHT_SPOT = 2.0;
`}};function gr(){return{uEnvironmentMaxMipLevel:{value:0,type:"f32"}}}function E(e,t){let r=e._gpuData[t.uid];if(!r){let o=gt(e._lightDataList.data,e._shadowDataList.data,gr()),a=new Ae({global:o,uEnvironmentTexture:V.source,uBrdfLutTexture:O.EMPTY.source,uMaterialStorage:P.source,uShadowMap:Je.source,uBonePitTexture:O.EMPTY.source,uOpaqueDepthTexture:O.EMPTY.source,uOpaqueColorTexture:O.EMPTY.source,uMorphTexture:O.EMPTY.source,uGeometryTexture:P.source,uMeshStoreTexture:P.source,uRenderInstanceTexture:P.source,batchTransform:t.material3d.batcher.batchTransform,uInstanceStoreTexture:P.source});r=new tr(o,a,{opaqueColor:{group:a,slot:"uOpaqueColorTexture"},opaqueDepth:{group:a,slot:"uOpaqueDepthTexture"},shadowMap:{group:a,slot:"uShadowMap"}}),e._gpuData[t.uid]=r}return r}var rr=class{static extension={type:[L.WebGLSystem],name:"lighting3d"};_renderer;constructor(e){this._renderer=e}update(e,t){let r=e.passByBit[C.SHADOW];r?.beginFrame(e);let o=E(e,this._renderer).globalUniformGroup.uniforms,a=o.uGlobalLightParams;a[0]=0,a[1]=0,a[2]=0;let i=e.environment;i!==null&&!(i instanceof W)&&bt(i,o.uHemisphereSky,o.uHemisphereGround,o.uHemisphereUp);let n=e._lightDataList;n.reset();for(let s=0;s<t.length;s++){let l=t[s];if(l._worldVisible){if(l.type==="ambient"){rt(a,0,l.color,l.intensity);continue}n.count>=32||(r?.prepareShadow(l,e),n.add(l))}}a[3]=n.count}};function or(e){let t=e?" * 2":"";return{name:e?"morphTargetNormalGl":"morphTargetGl",bindings:{global:{uMorphTexture:"texture_2d<f32>",uGeometryTexture:"texture_2d<u32>"}},gl:{vertex:{header:`
        vec4 fetchMorphTexel(int texel) {
          return texelFetch(uMorphTexture, ${B("texel")}, 0);
        }

        float fetchMorphWeight(int index) {
          return fetchMorphTexel(index >> 2)[index & 3];
        }

        uvec4 fetchGeometryMorphFacts(int geometryIndex) {
          int texel = geometryIndex * 2 + 1;
          return texelFetch(uGeometryTexture, ${B("texel")}, 0);
        }
      `,input:`
        if (morphData.x != 0.0) {
          uvec4 morphFacts = fetchGeometryMorphFacts(int(morphData.y));
          int morphTargetCount = int(morphFacts.y);
          int vidLocal = gl_VertexID - int(morphFacts.z);
          int morphDeltaTexel = int(morphFacts.x) / 4 + vidLocal * morphTargetCount${t};
          int morphWeightIndex = int(morphData.x);
          vec3 morphedPosition = position.xyz;${e?`
          vec3 morphedNormal = normal;`:""}
          for (int morphIndex = 0; morphIndex < morphTargetCount; morphIndex++) {
            float morphWeight = fetchMorphWeight(morphWeightIndex + morphIndex);
            if (morphWeight != 0.0) {
              morphedPosition += fetchMorphTexel(morphDeltaTexel + morphIndex${t}).xyz * morphWeight;${e?`
              morphedNormal += fetchMorphTexel(morphDeltaTexel + morphIndex * 2 + 1).xyz * morphWeight;`:""}
            }
          }
          position = vec4(morphedPosition, position.w);${e?`
          normal = normalize(morphedNormal);`:""}
        }
      `}}}}var le=or(!1),ue=or(!0);function q(e){return Number.isInteger(e)?`${e}.0`:`${e}`}function xr(e){let t=e.some(([a,i])=>a!==0||i!==0),r=([a,i])=>a===0&&i===0?"uv":`uv + vec2(${q(a)}, ${q(i)}) * texelSize`,o=["      float currentDepth = depth - params.x;"];if(t&&o.push("      float texelSize = 1.0 / params.z;"),o.push("      float fl = float(layer);",""),e.length===1)o.push(`      return texture(uShadowMap, vec4(${r(e[0])}, fl, currentDepth));`);else{let a=e.map(i=>`        texture(uShadowMap, vec4(${r(i)}, fl, currentDepth))`).join(` +
`);o.push(`      float shadow =
${a};`,"",`      return shadow / ${q(e.length)};`)}return o.join(`
`)}function ce(e){return{name:`shadowGl:${e}`,structs:{ShadowData:Y},bindings:{global:{uShadowMap:"texture_depth_2d_array",uShadowData:`array<vec4<f32>, ${z*6}>`}},gl:{header:`

    ShadowData getShadowData(int index) {
      int offset = index * 6;
      ShadowData sd;
      sd.lightSpaceMatrix = mat4(
        uShadowData[offset + 0],
        uShadowData[offset + 1],
        uShadowData[offset + 2],
        uShadowData[offset + 3]
      );
      sd.shadowParams = uShadowData[offset + 4];
      sd.cascadeSplits = uShadowData[offset + 5];
      return sd;
    }

    float sampleShadowLayer(int layer, mat4 lightSpaceMatrix, vec3 worldPos, vec3 normal, vec3 params, float NdotL) {
      vec3 biasedPos = worldPos + normal * (params.y * (1.0 - NdotL));
      vec4 lightSpacePos = lightSpaceMatrix * vec4(biasedPos, 1.0);
      vec3 projPos = lightSpacePos.xyz / lightSpacePos.w;

      vec2 uv = projPos.xy * 0.5 + 0.5;
      float depth = projPos.z * 0.5 + 0.5;

      vec3 uvd = vec3(uv, depth);
      if (any(notEqual(clamp(uvd, 0.0, 1.0), uvd))) {
        return 1.0;
      }

${xr(Nt[e])}
    }

    float calculateShadow(
      Light light,
      vec3 worldPos,
      vec3 normal,
      float NdotL
    ) {
      int baseIndex = int(light.shadowDataIndex);

      if (baseIndex == -1) {
        return 1.0;
      }

      ShadowData base = getShadowData(baseIndex);
      int last = int(base.shadowParams.w) - 1;

      if (last < 1) {
        return sampleShadowLayer(baseIndex, base.lightSpaceMatrix, worldPos, normal, base.shadowParams.xyz, NdotL);
      }

      float viewDepth = -(uViewMatrix * vec4(worldPos, 1.0)).z;
      vec3 splits = base.cascadeSplits.xyz;

      vec3 crossed = step(splits, vec3(viewDepth));
      int cascadeIndex = int(min(dot(crossed, vec3(1.0)), float(last)));

      int idx = baseIndex + cascadeIndex;
      ShadowData sd = getShadowData(idx);
      float shadow = sampleShadowLayer(idx, sd.lightSpaceMatrix, worldPos, normal, sd.shadowParams.xyz, NdotL);

      if (cascadeIndex == last) {
        return shadow;
      }

      vec3 hot = vec3(float(cascadeIndex == 0), float(cascadeIndex == 1), float(cascadeIndex == 2));
      float splitFar = dot(splits, hot);
      float splitNear = dot(splits, vec3(hot.y, hot.z, 0.0));

      float band = max((splitFar - splitNear) * ${q(pt)}, 1e-4);
      float blend = clamp((viewDepth - splitFar + band) / band, 0.0, 1.0);

      if (blend <= 0.0) {
        return shadow;
      }

      ShadowData nd = getShadowData(idx + 1);
      float next = sampleShadowLayer(idx + 1, nd.lightSpaceMatrix, worldPos, normal, nd.shadowParams.xyz, NdotL);

      return mix(shadow, next, blend);
    }
  `}}}var me={hard:ce("hard"),pcf:ce("pcf"),"pcf-high":ce("pcf-high")};var F={name:"skinningGl",attributes:{aJoints:"uint8x4",aWeights:"float32x4"},bindings:{global:{uBonePitTexture:"texture_2d<f32>"}},gl:{vertex:{header:`
        void getBoneRows(uint jointIndex, uint bonePitIndex, out vec4 r0, out vec4 r1, out vec4 r2) {
          int baseTexel = int(bonePitIndex + jointIndex) * 3;

          r0 = texelFetch(uBonePitTexture, ${B("baseTexel")}, 0);
          r1 = texelFetch(uBonePitTexture, ${B("baseTexel + 1")}, 0);
          r2 = texelFetch(uBonePitTexture, ${B("baseTexel + 2")}, 0);
        }
      `,input:`
        vec4 skinRow0, skinRow1, skinRow2;
        vec4 b0, b1, b2;

        getBoneRows(uint(aJoints.x), uint(bonePitIndex), b0, b1, b2);
        skinRow0 = b0 * aWeights.x;
        skinRow1 = b1 * aWeights.x;
        skinRow2 = b2 * aWeights.x;

        getBoneRows(uint(aJoints.y), uint(bonePitIndex), b0, b1, b2);
        skinRow0 += b0 * aWeights.y;
        skinRow1 += b1 * aWeights.y;
        skinRow2 += b2 * aWeights.y;

        getBoneRows(uint(aJoints.z), uint(bonePitIndex), b0, b1, b2);
        skinRow0 += b0 * aWeights.z;
        skinRow1 += b1 * aWeights.z;
        skinRow2 += b2 * aWeights.z;

        getBoneRows(uint(aJoints.w), uint(bonePitIndex), b0, b1, b2);
        skinRow0 += b0 * aWeights.w;
        skinRow1 += b1 * aWeights.w;
        skinRow2 += b2 * aWeights.w;

        position = vec4(dot(skinRow0, position), dot(skinRow1, position), dot(skinRow2, position), position.w);
        normal = vec3(dot(skinRow0.xyz, normal), dot(skinRow1.xyz, normal), dot(skinRow2.xyz, normal));
        tangent = vec3(dot(skinRow0.xyz, tangent), dot(skinRow1.xyz, tangent), dot(skinRow2.xyz, tangent));
      `}}};var br={float32:"float",float32x2:"vec2",float32x3:"vec3",float32x4:"vec4",sint32:"int",sint32x2:"ivec2",sint32x3:"ivec3",sint32x4:"ivec4",uint32:"uint",uint32x2:"uvec2",uint32x3:"uvec3",uint32x4:"uvec4",float16x2:"vec2",float16x4:"vec4",unorm8x2:"vec2",unorm8x4:"vec4",snorm8x2:"vec2",snorm8x4:"vec4",uint8x2:"uvec2",uint8x4:"uvec4",sint8x2:"ivec2",sint8x4:"ivec4",unorm16x2:"vec2",unorm16x4:"vec4",snorm16x2:"vec2",snorm16x4:"vec4",uint16x2:"uvec2",uint16x4:"uvec4",sint16x2:"ivec2",sint16x4:"ivec4"};function Sr(e){let t=br[e];return t||(T(`[compileAttributesGlsl] Unknown vertex format: "${e}"`),"vec4")}function vr(e,t,r){T(`[compileAttributesGlsl] Attribute "${e}" redefined with different format: "${r}" \u2192 "${t}". Keeping original.`)}function Tr(e,t={}){let{useLocations:r=!0}=t,o=new Map;for(let n of e)if(n.attributes)for(let[s,l]of Object.entries(n.attributes))o.has(s)?o.get(s)!==l&&vr(s,l,o.get(s)):o.set(s,l);let a=[],i=0;for(let[n,s]of o){let l=Sr(s);r?a.push(`layout(location = ${i++}) in ${l} ${n};`):a.push(`in ${l} ${n};`)}return a.join(`
`)}var de={collectData(e){if(e.stage==="vertex"){let t=e.data.glsl??={};t.attributes??=Tr(e.bits,{useLocations:e.glslOptions?.useLocations})}},injectCode(e){return e.stage==="vertex"?{header:e.data.glsl.attributes}:{}}};var $={f32:"float",i32:"int",u32:"uint","vec2<f32>":"vec2","vec3<f32>":"vec3","vec4<f32>":"vec4","vec2<i32>":"ivec2","vec3<i32>":"ivec3","vec4<i32>":"ivec4","vec2<u32>":"uvec2","vec3<u32>":"uvec3","vec4<u32>":"uvec4"},N={...$,bool:"bool","mat2x2<f32>":"mat2","mat3x3<f32>":"mat3","mat4x4<f32>":"mat4","mat2x3<f32>":"mat2x3","mat2x4<f32>":"mat2x4","mat3x2<f32>":"mat3x2","mat3x4<f32>":"mat3x4","mat4x2<f32>":"mat4x2","mat4x3<f32>":"mat4x3","texture_2d<f32>":"sampler2D","texture_2d<u32>":"usampler2D","texture_2d<i32>":"isampler2D","texture_2d_array<f32>":"sampler2DArray","texture_3d<f32>":"sampler3D","texture_cube<f32>":"samplerCube",texture_depth_2d:"sampler2DShadow",texture_depth_2d_array:"sampler2DArrayShadow",texture_depth_cube:"samplerCubeShadow",texture_depth_cube_array:"samplerCubeArrayShadow",sampler:"",sampler_comparison:""};function ar(e){let t=e.match(/^array<(.+),\s*(\d+)>$/);return t?{baseType:t[1],size:t[2]}:null}function ir(e){let t=ar(e);if(t){let o=N[t.baseType]??t.baseType;return o?{glslType:o,arraySize:t.size}:null}let r=N[e];return r!==void 0?r||null:e}var wr=new Set(["sampler2D","usampler2D","isampler2D","sampler2DArray","sampler3D","samplerCube","sampler2DShadow","sampler2DArrayShadow","samplerCubeShadow","samplerCubeArrayShadow"]);function X(e){return`u${ie(e)}`}function R(e,t){return`${e}_${t}`}function yr(e){let t=ar(e),r=t?t.baseType:e;return/^mat[234]x2</.test(r)?!t&&r==="mat2x2<f32>":!t||r.startsWith("vec4")||r.startsWith("mat")}function _r(e){let t=N[e];return t!==void 0&&t||e}function pe(e,t,r){T(`[collectBindingsGlsl] Binding "${e}" redefined with different type: "${r}" \u2192 "${t}". Keeping original.`)}function Gr(e,t){let r=Fe(t),o=Object.create(null);for(let{name:i}of r)o[i]={uniformGroups:Object.create(null),resources:Object.create(null),uniformBuffers:Object.create(null)};let a=Object.create(null);for(let i of e)if(i.structs)for(let[n,s]of Object.entries(i.structs))n in a||(a[n]=s);for(let i of e)if(i.bindings)for(let[n,s]of Object.entries(i.bindings)){if(!s)continue;let l=ie(n),u=n in o;for(let{name:m,spec:f,uniformGroup:d}of ze(s,n)){let c=Ve(f);if(He(c))continue;if(Ye(c)){if(!u)continue;let b=Ke(c);if(!b){T(`[collectBindingsGlsl] Bit "${i.name}" binding "${m}" has invalid uniform buffer type: "${c}". Expected format: uniform<StructName>`);continue}let x=o[n].uniformBuffers;m in x?x[m]!==b&&pe(m,b,x[m]):(x[m]=b,a[b]??={});continue}let g=ir(c);if(!g)continue;let h=typeof g=="object",p=h?g.glslType:g,S=h?g.arraySize:void 0;if(wr.has(p)){if(u){let b=o[n].resources;m in b?b[m]!==p&&pe(m,p,b[m]):b[m]=p}}else{let b=u?d:n;if(u){let v=o[n].uniformGroups[b]??=Object.create(null);m in v||(v[m]={glslType:p,arraySize:S})}if(b!==n)continue;l in a||(a[l]={});let x=a[l];x[m]&&x[m]!==c?pe(m,c,x[m]):x[m]=c}}}return{groups:r,bindGroups:o,structs:a}}function Br(e,t,r){if(!yr(r))throw new Error(`[emitBindingsGlsl] Field "${t}" of uniform block "${e}" is "${r}", which std140 lays out differently from WGSL. A buffer-backed block takes scalars, vectors, mat2x2<f32>, matrices of vec3 or vec4 columns, and arrays of 16-byte elements.`);if(r==="mat2x2<f32>")return[`  vec2 ${R(t,0)};`,`  vec2 ${R(t,1)};`];let o=ir(r);return[`  ${J(t,typeof o=="object"?o:{glslType:o})};`]}function J(e,t){return t.arraySize?`${t.glslType} ${e}[${t.arraySize}]`:`${t.glslType} ${e}`}function Dr(e,t){let{groups:r,bindGroups:o}=e;for(let i in o){let{uniformBuffers:n}=o[i];for(let s in n){let l=n[s];if(Object.keys(t[l]??{}).length===0)throw new Error(`[emitBindingsGlsl] Binding "${s}" is "uniform<${l}>", but no bit declares fields for a "${l}" struct.`)}}let a=[];for(let i in t){let n=i.charAt(0).toLowerCase()+i.slice(1);if(o[n]?.uniformGroups[n])continue;let s=t[i];a.push(`struct ${i} {`);for(let[l,u]of Object.entries(s))a.push(`  ${_r(u)} ${l};`);a.push("};")}for(let{name:i,ubo:n}of r){let s=o[i],l=s.uniformGroups[i];if(l&&n){a.push(`layout(std140) uniform ${i} {`);for(let u in l)a.push(`  ${J(u,l[u])};`);a.push("};")}else if(l)for(let u in l)a.push(`uniform ${J(u,l[u])};`);for(let u in s.resources)a.push(`uniform ${s.resources[u]} ${u};`);for(let u in s.uniformBuffers){let m=t[s.uniformBuffers[u]];a.push(`layout(std140) uniform ${u} {`);for(let f in m)a.push(...Br(u,f,m[f]));a.push(`} ${X(u)};`)}for(let u in s.uniformGroups){if(u===i)continue;let m=s.uniformGroups[u];for(let f in m)a.push(`uniform ${J(f,m[f])};`)}}return a.join(`
`)}var fe={collectData(e){let t=e.data.glsl??={};t.bindingGroups===void 0&&(t.bindingGroups=Gr(e.bits,e.template),e.data.structs=t.bindingGroups.structs)},injectCode(e){let t=e.data.glsl;return t.bindings??=Dr(t.bindingGroups,e.data.structs),{header:t.bindings}}};var Mr="{{writeOutputs}}";function nr(e){return`frag${e[0].toUpperCase()}${e.slice(1)}`}function Pr(e,t){let r=["struct Outputs {"];for(let o in e)r.push(`  ${$[e[o]]} ${o};`);r.push("};","");for(let o=0;o<t.length;o++)e[t[o]]&&r.push(`layout(location = ${o}) out ${$[e[t[o]]]} ${nr(t[o])};`);return r.join(`
`)}var he={collectData(e){e.templateString.includes(Mr)&&(e.data.outputs=ke(e.bits))},injectCode(e){let t=e.data.outputs;if(!t)return{};let r=e.outputLocations,o=[],a=[];for(let i in t)o.push(`${$[t[i]]}(0)`);for(let i=0;i<r.length;i++)t[r[i]]&&a.push(`${nr(r[i])} = outputs.${r[i]};`);return{header:Pr(t,r),declareOutputs:`Outputs outputs = Outputs(${o.join(", ")});`,writeOutputs:a.join(`
`)}}};var ge={collectData(e){e.data.groupMap||(e.data.groupMap=Vt(e.bits,e.template))}};var xe={collectData(e){e.data.headers||(e.data.headers=e.bits.map(t=>t.gl?.header).filter(t=>!!(t&&/\S/.test(t))))},injectCode(e){return{header:e.data.headers.join(`
`)}}};var $r=new Set(["position","frontFacing","sampleIndex","sampleMask"]);function sr(e){return e==="i32"||e==="u32"||e.includes("<i32>")||e.includes("<u32>")}function lr(e){let t=$[e];return t||(T(`[compileInterStageGlsl] Unknown inter-stage type: "${e}"`),"vec4")}function Ir(e,t,r){T(`[compileInterStageGlsl] Inter-stage variable "${e}" redefined with different type: "${r}" \u2192 "${t}". Keeping original.`)}function Cr(e,t={}){let{useLocations:r=!0}=t,o=new Map;for(let s of e)if(s.interStage)for(let[l,u]of Object.entries(s.interStage))$r.has(l)||(o.has(l)?o.get(l)!==u&&Ir(l,u,o.get(l)):o.set(l,u));let a=[],i=0;for(let[s,l]of o){let u=lr(l),m=sr(l)?"flat ":"";r?a.push(`layout(location = ${i++}) ${m}out ${u} ${s};`):a.push(`${m}out ${u} ${s};`)}let n=[];i=0;for(let[s,l]of o){let u=lr(l),m=sr(l)?"flat ":"";r?n.push(`layout(location = ${i++}) ${m}in ${u} ${s};`):n.push(`${m}in ${u} ${s};`)}return{vertex:a.join(`
`),fragment:n.join(`
`)}}var be={collectData(e){let t=e.data.glsl??={};t.interStage??=Cr(e.bits,{useLocations:e.glslOptions?.useLocations})},injectCode(e){let t=e.data.glsl.interStage;return{header:e.stage==="vertex"?t.vertex:t.fragment}}};var Se={collectData(e){e.data.overrides=qt(e.bits)},injectCode(e){let t=e.glslOptions?.overrides??{};return{header:Jt(e.data.overrides,t)}}};var Q="#version 300 es",Lr=`precision highp float;
precision highp int;
precision highp sampler2D;
precision highp usampler2D;
precision highp isampler2D;
precision highp sampler3D;
precision highp samplerCube;
precision highp sampler2DArray;
precision highp sampler2DShadow;
precision highp samplerCubeShadow;
precision highp sampler2DArrayShadow;`,ve={preCompile(e){let{templateString:t}=e;if(!t.includes(Q)){T(`[compileShader] ${e.stage==="vertex"?"Vertex":"Fragment"} template has no '${Q}' line - highp precision will not be declared.`);return}e.templateString=t.replace(Q,`${Q}
${Lr}`)}};var Or=/\{\{(.*?)\}\}/g;function Ar(e){let t=new Set;for(let r of Object.values(e))for(let o of r)if(o)for(let a of o.matchAll(Or))t.add(a[1]);return t}function Er(e,t,r){let o=zt(e),a=Ar(t);for(let[i,n]of Object.entries(t))n.some(s=>s&&/\S/.test(s))&&!o.has(i)&&!a.has(i)&&T(`[compileShader] ${r==="vertex"?"Vertex":"Fragment"} generated code for slot {{${i}}} but template doesn't have it.`)}var Te={injectCode(e){if(!e.stage)return{};let t=Wt(e.bits,"gl",e.stage),r={};for(let[a,i]of Object.entries(t))r[a]=i.join(`
`);let o={};for(let[a,i]of Object.entries(r))o[a]=[i];return Er(e.templateString,o,e.stage),r}};function Rr(e,t){if(e.type==="mat2x2<f32>")return`mat2(uintBitsToFloat(${t}.xy), uintBitsToFloat(${t}.zw))`;let r=`${t}${e.swizzle}`;return e.scalar==="u32"?r:e.scalar==="i32"?`${e.type==="vec4<i32>"?"ivec4":"int"}(${r})`:`uintBitsToFloat(${r})`}function k(e){let t=[];t.push(`${e.struct} ${e.name}(uint index) {`),t.push(`  int base = ${e.base};`),t.push(`  ${e.struct} m;`);for(let[r,o]of Kt(e.fields,e.read)){t.push(`  uvec4 t${r} = ${e.load(`base + ${r}`)};`);for(let a of o)t.push(`  m.${a.name} = ${Rr(a,`t${r}`)};`)}return t.push("  return m;"),t.push("}"),t.join(`
`)}function Fr(e){let{layout:t,loaded:r,varyings:o}=e,a={},i=["Instance instance = getInstance(renderInstance.x);"],n=["Instance instance;"];for(let s of o){let l=t.struct[s],u=Ht(s),m=l==="vec4<f32>"?`floatBitsToUint(instance.${s})`:l==="vec4<i32>"?`uvec4(instance.${s})`:`instance.${s}`,f=l==="vec4<f32>"?`uintBitsToFloat(${u})`:l==="vec4<i32>"?`ivec4(${u})`:u;a[u]="vec4<u32>",i.push(`${u} = ${m};`),n.push(`instance.${s} = ${f};`)}return{name:`instanceAccess:${t.key}`,interStage:a,bindings:{global:{uInstanceStoreTexture:"texture_2d<u32>"}},gl:{vertex:{header:k({name:"getInstance",struct:"Instance",fields:t.struct,read:r,base:`int(index) * ${t.stride/4}`,load:s=>`texelFetch(uInstanceStoreTexture, ${B(s)}, 0)`}),storeAccess:i.join(`
  `)},fragment:o.length?{storeAccess:n.join(`
  `)}:void 0}}}var we={collectData(e){if(!K(e.bits))return;let t=Yt(e.bits,"gl",e.instanceLayout,e.template);e.bits=[...e.bits,Fr(t)]}};function ur(e,t,r){t&&/\S/.test(t)&&!e.includes("{{header}}")&&T(`[compileShader] ${r==="vertex"?"Vertex":"Fragment"} template missing {{header}} slot - bindings, attributes, and inter-stage variables will not be injected.`)}function U(e){let{bits:t,template:r,extraPlugins:o,instanceLayout:a,outputLocations:i=Ne,...n}=e,s=Xt(t),l=[we,ve,ge,Se,fe,be,he,de,xe,Te],u=o?[...o,...l]:l,m={bits:s,template:r,templateString:r.gl.vertex,data:{},stage:"vertex",glslOptions:n,instanceLayout:a,outputLocations:i},f=se(m,u);ur(r.gl.vertex,m.data.headers.join(""),"vertex");let d={bits:s,template:r,templateString:r.gl.fragment,data:m.data,stage:"fragment",glslOptions:n,instanceLayout:a,outputLocations:i},c=se(d,u);return ur(r.gl.fragment,d.data.headers.join(""),"fragment"),{vertex:f,fragment:c,structs:d.data.structs??{},groupMap:d.data.groupMap,bits:d.bits}}function Nr(e){return k({name:"getMaterial",struct:"Material",fields:e,base:"int(index)",load:t=>`texelFetch(uMaterialStorage, ${B(t)}, 0)`})}var ye={injectCode(e){let t=e.data.structs?.Material;return t?{textureGetters:Nr(t),storeAccess:"Material material = getMaterial(vMaterialIndex);"}:{}}};var _e=X("material");function kr(e){let t=["Material getMaterial() {","  Material m;"];for(let r in e){let o=e[r]==="mat2x2<f32>"?`mat2(${_e}.${R(r,0)}, ${_e}.${R(r,1)})`:`${_e}.${r}`;t.push(`  m.${r} = ${o};`)}return t.push("  return m;","}"),t.join(`
`)}var Ge={injectCode(e){let t=e.data.structs?.Material;return t?{textureGetters:kr(t),storeAccess:"Material material = getMaterial();"}:{}}};var cr={atlas:null,indexCount:void 0,firstIndex:void 0},Ur=new Float32Array(24),Be=class{batchTransform=new Ce({uBatchWorldMatrix:{value:new Re,type:"mat4x4<f32>"}},{isStatic:!0,ubo:!1});build(e){let{renderables:t,list:r,globalBindGroup:o,passBit:a,bindsMaterial:i}=e,n=t.count,s=r.commandList;if(n===0)return 0;s.clear(),this._ensureCapacity(r,n);let l=t.indices,u=t.items,m=r.glData,f=m.indexStaging,d=u[l[0]],c=d._passCache[a],g=c.shader,h=c.batchKey,p=d.geometry,S=ae(h,c.state),b=c.topology,x=d.material,v=p._geometryAtlasAllocation||cr,D=v.atlas?v.atlas.geometry:p,M=v.firstIndex,G=v.indexCount,y=0,_=x;i&&s.captureMaterialTextures(x),f[0]=d._storeIndex;for(let w=1;w<n;w++){d=u[l[w]],c=d._passCache[a],f[w]=d._storeIndex;let I=d.material,ee=c.batchKey!==h;if(!ee&&(!i||I===x))continue;if(!ee&&x._textureSetId===I._textureSetId){x=I;continue}this._recordCommand(s,r.drawData,o,i?_._getMergedBindGroup():void 0,g,S,D,M,G,y,w-y,b,h,i?_._textureSetId:0,i),y=w;let hr=I!==x;x=I,ee&&(h=c.batchKey,p=d.geometry,g=c.shader,S=ae(h,c.state),b=c.topology,v=p._geometryAtlasAllocation||cr,D=v.atlas?v.atlas.geometry:p,M=v.firstIndex,G=v.indexCount),_=I,i&&hr&&s.captureMaterialTextures(I)}return this._recordCommand(s,r.drawData,o,i?_._getMergedBindGroup():void 0,g,S,D,M,G,y,n-y,b,h,i?_._textureSetId:0,i),s.endBuild(),m.lastVisibilityDirtyId=-1,n}draw(e,t,r,o,a){let i=t.glData.indexTexture;if(!i)return;let n=o!==null&&r.cull!=="off";(n||t.glData.lastVisibilityDirtyId!==r._visibilityDirtyId)&&this._compact(t,r,n?o:null,i),this.batchTransform.uniforms.uBatchWorldMatrix=r.renderData.worldTransform,this.batchTransform.update();let s=e.gl,l=e.shader,u=e.geometry,m=e.state,f=t.commandList,d=f.count,c=t.drawData.drawCalls;for(let g=0;g<d;g++){let h=g*5;if(c[h+1]===0||c[h]===0)continue;let p=f.commands[g];p.shader.groups[0]=p.globalBindGroup,p.shader.groups[1]=a.bindGroup,p.batchBindGroup&&(p.shader.groups[2]=p.batchBindGroup),l.bind(p.shader),u.bind(p.geometry,l._activeProgram),p.state&&m.set(p.state);let S=l._getProgramData(l._activeProgram).uniformData.uInstanceBase?.location;S!==void 0&&s.uniform1i(S,c[h+4]),u.draw(p.topology,c[h],c[h+2],c[h+1])}}_compact(e,t,r,o){let a=e.glData,i=e.commandList.count,n=e.drawData.drawCalls,s=e.view.count,l=t.storeBuffer.visible;r!==null&&t._ensureSpheres();let u=t.storeBuffer.boundingSpheres,m=a.indexStaging,f=o.data,d=r!==null?mt(r.planesData,t.storeBuffer.data):null,c=d??Ur,g=s,h=0;for(let p=0;p<i;p++){let S=n[p*5+4],b=p+1<i?n[(p+1)*5+4]:s,x=S;for(let v=S;v<b;v++){let D=m[v];if(l[D]!==0){if(d!==null){let M=D*4,G=u[M+3];if(G>=0){let y=u[M],_=u[M+1],w=u[M+2];if(c[0]*y+c[1]*_+c[2]*w+c[3]<-G||c[4]*y+c[5]*_+c[6]*w+c[7]<-G||c[8]*y+c[9]*_+c[10]*w+c[11]<-G||c[12]*y+c[13]*_+c[14]*w+c[15]<-G||c[16]*y+c[17]*_+c[18]*w+c[19]<-G||c[20]*y+c[21]*_+c[22]*w+c[23]<-G)continue}}f[x]!==D&&(f[x]=D,x<g&&(g=x),h=x+1),x++}}n[p*5+1]=x-S}o.upload(g,h),e.glData.lastVisibilityDirtyId=t._visibilityDirtyId}_ensureCapacity(e,t){let r=e.glData,o=r.indexTexture??=new ut(Math.max(256,t));o.ensureCapacity(t),(!r.indexStaging||r.indexStaging.length<o.data.length)&&(r.indexStaging=new Uint32Array(o.data.length))}_recordCommand(e,t,r,o,a,i,n,s,l,u,m,f,d,c,g){let h=e.next();h.geometry=n,h.shader=a,h.globalBindGroup=r,h.batchBindGroup=o,h.state=i,h.topology=f,h.batchKey=d,h.textureSetId=c,h.merged=g,e.captureGeometry(n);let p=(e.count-1)*5,S=t.ensureCapacity(e.count);S[p]=l??(n.indexCount||n.indexBuffer.data.length),S[p+1]=m,S[p+2]=s??0,S[p+3]=0,S[p+4]=u}};var jr=16777216,Wr={"point-list":0,"line-list":1,"line-strip":2,"triangle-list":3,"triangle-strip":4},mr=new Map,Vr=0;function zr(e){let t=mr.get(e);return t===void 0&&(t=Vr++,mr.set(e,t)),t}function De(e,t,r){let o=((t.data*32+t._blendModeId)*8+Wr[r])*256+zr(t.polygonOffset);return e*16777216+o}function Hr(e,t,r){let o=[`vec4 ${e}Direct(vec2 uv) {`,`  return textureLod(uMaterialTexture${t}, uv, 0.0);`,"}"];return r&&o.push(`vec4 ${e}(vec2 uv) {`,`  return texture(uMaterialTexture${t}, uv);`,"}"),o}function Z(e){return{collectData(t){t.bits.some(r=>r.name.startsWith("materialBindings:"))||t.bits.unshift(Ct(t.bits,e))},injectCode(t){let r=0,o=[],a=t.stage==="fragment";for(let i of t.bits)if(i.textures)for(let n of i.textures){let s=`sample${n[0].toUpperCase()}${n.slice(1)}`;o.push(...Hr(s,r,a)),r++}return{textureGetters:o.join(`
`)}}}}var Yr=new Ue({}),Kr={direct:[ne,Ge,Z("direct")],merged:[ne,ye,Z("merged")]},qr=`#version 300 es

{{header}}
{{textureGetters}}

void main() {
  mat4 modelMatrix;

  vec4 position;
  vec3 normal = vec3(0.0, 0.0, 1.0);
  vec3 tangent = vec3(0.0);
  vec2 uv = vec2(0.0);

  {{input}}

  {{storeAccess}}

  {{beforeTransform}}

  vec4 worldPosition = modelMatrix * position;
  mat3 modelMatrix3 = mat3(modelMatrix);

  vec3 normalScale = 1.0 / vec3(
    dot(modelMatrix3[0], modelMatrix3[0]),
    dot(modelMatrix3[1], modelMatrix3[1]),
    dot(modelMatrix3[2], modelMatrix3[2])
  );
  vec3 worldNormal = modelMatrix3 * (normal * normalScale);
  gl_Position = uViewProjectionMatrix * worldPosition;

  {{afterTransform}}

  {{end}}

  vPosition = worldPosition.xyz;
  vNormal   = worldNormal;
  vUV       = uv;
}`,Jr=`#version 300 es

{{header}}

{{textureGetters}}

void main() {
  {{declareOutputs}}
  vec3 normal = normalize(vNormal);
  vec3 albedo = vec3(1.0);
  vec3 finalColor;
  float alpha = 1.0;

  {{storeAccess}}

  {{material}}

  finalColor = albedo;

  {{lighting}}

  finalColor *= inputExposure(uExposure, uDisplayExposure);

  {{end}}

  outputs.color = vec4(finalColor * alpha, alpha);

  {{writeOutputs}}
}`,Xr={name:"layout",overrideDefs:{HAS_UVS:{type:"u32",required:!0}},outputs:{color:"vec4<f32>"},interStage:{vNormal:"vec3<f32>",vUV:"vec2<f32>",vPosition:"vec3<f32>",vMaterialIndex:"u32"}},Qr={bindGroups:[{name:"global",ubo:!0},"camera","batch"],gl:{vertex:qr,fragment:Jr}},dr=class{static extension={type:[L.WebGLSystem],name:"material3d"};batcher=new Be;_destroyed=!1;_renderer;_shaderCache=new Map;constructor(e){this._renderer=e}computeBatchKey(e,t){let r=e._passCache[t];return De(r.shader.uid,r.state,r.topology)}compilePassShader(e,t){let r=U({bits:[A,H,...e],template:t,useLocations:!1});return oe(r.bits,t),j.from({gl:r,groups:{},groupMap:r.groupMap})}compileIsolatedShader(e,t,r){let o=U({bits:e,template:t,useLocations:!1});return j.from({gl:o,groups:r,groupMap:o.groupMap})}compileShader(e,t,r,o,a=!1,i={useLocations:!1},n="direct"){let s=[],l="";(e.includeGlobal??!0)&&(s.push(A),l+=`${A.name}|`),(e.includeCamera??!0)&&(s.push(H),l+=`${H.name}|`),s.push(...e.bitsGl),l+=e.keyGl;let u=Rt(t.geometry.attributes.aPosition.format);re(u),s.push(u),l+=`|${u.name}`,t._morph&&(t.geometry.hasMorphNormals?(s.push(ue),l+="|morphN"):(s.push(le),l+="|morph")),t.skeleton&&(re(F),s.push(F),l+=`|${F.name}`),r.instanceStoreBuffer&&K(s)&&(l+=`|inst:${r.instanceStoreBuffer.layout.key}`),l+=`|${n}`;let m=this._shaderCache.get(l);if(!m){let f=U({bits:s,template:e.template,extraPlugins:o,instanceLayout:r.instanceStoreBuffer?.layout,...i,overrides:e.overrides,outputLocations:e.outputLocations});oe(f.bits,e.template),m={shader:j.from({gl:f,groups:{},overrides:e.overrides,groupMap:f.groupMap}),layout:Xe(f.bits)},this._shaderCache.set(l,m)}return a&&(Ze(m.layout,t.material),Qe(m.layout,t.material)),m.shader}ensureMaterial(e,t,r){let o=e.material;this._renderer.renderPipes.view3d.materialStoreBuffer.register(o);let a=this.compileShader(this._materialDescriptor(e,r),e,t,Kr.merged,!0,{useLocations:!1},"merged"),i=o._passBit&C.MATERIAL_PASS_MASK,n=o._passes[i],s=n&&n.state||o.state,l=n&&n.topology||o.topology||e.geometry.topology,u=e._passCache[i];return u?(u.shader=a,u.state=s,u.topology=l,u.lastGeometryUid=-1):e._passCache[i]=new je(a,s,l),a}_materialDescriptor(e,t){let r=e.geometry,o=e.material,a=o.fog?t._fogBit:null,i=t._toneMappingBit,n=!!r.attributes.aColor&&o.vertexColors,s=Dt(o,i,!!a||n),l=o.getPrimaryDescriptor(t),u=[A,Xr,It,s];r.attributes.aNormal&&u.push(Ot),r.attributes.aUV&&u.push(Ut(r.attributes.aUV.format)),o.doubleSided&&u.push(Mt),o.flatShading&&u.push(Pt);let m=o.textures.normal;m&&m!==qe&&r.attributes.aUV&&u.push(r.attributes.aTangent?kt:At),n&&u.push(jt);let f=e.material.lit;e.billboardMode!=="none"&&u.push(Lt(e.billboardMode,f));let d=!!r.attributes.aTangent;for(let h=0;h<l.bitsGl.length;h++){let p=l.bitsGl[h];u.push(d?ot(p):p)}o.alphaMode==="opaque"&&u.push(Gt),a&&u.push(a),s!==Bt&&i&&u.push(o._skipsToneCurve?St:i),f&&u.push(e.receiveShadow&&t._hasShadows?me[t.shadowFilter]:Et,at(i!==null));let c=t.passByBit[o._passBit&C.MATERIAL_PASS_MASK],g=We(u,c,!!l.template);return Yr.update({bitsGl:u,template:l.template??Qr,overrides:{HAS_UVS:r.attributes.aUV?1:0,...l.overrides},outputLocations:g,includeGlobal:!1})}destroy(){if(!this._destroyed){this._destroyed=!0;for(let{shader:e}of this._shaderCache.values())e.destroy();this._shaderCache=null}}};function Me(e){let{pipe:t,bit:r,bindsMaterial:o,session:a,alwaysRebuild:i,sortBatch:n}=e,{view3d:s}=a,l=t.renderer.material3d.batcher,u=e.camera??s.camera,m=ct(u),f=u.cullFrustum;m.setViewport(a.activeViewport);for(let d of s._meshBatches){if(!d.renderData._worldVisible)continue;let c=d.drawLists[r];if(!c)continue;let g=c.view;if(g.count===0)continue;let h;n?(n(g,d,m.position),h=c.isDrawStale()||c.isOrderStale()):h=c.nextBuild(s._updateTick,i),h&&(c.claimDrawBuilt(),l.build({renderables:g,list:c,globalBindGroup:a.globalBindGroup,passBit:r,bindsMaterial:o})),a.globalBindGroup.setResource(d.storeBuffer.texture.source,"uMeshStoreTexture"),c.glData.indexTexture&&a.globalBindGroup.setResource(c.glData.indexTexture.texture.source,"uRenderInstanceTexture"),a.globalBindGroup.setResource(d.instanceStoreBuffer?.texture.source??P.source,"uInstanceStoreTexture"),l.draw(t.renderer,c,d,f,m)}}var Pe={name:"shadowGlobalGl",bindings:{global:{uBonePitTexture:"texture_2d<f32>",uMorphTexture:"texture_2d<f32>",uGeometryTexture:"texture_2d<u32>"}}};var Zr={bindGroups:[{name:"global",ubo:!0},"camera"],gl:{vertex:`#version 300 es

{{header}}

void main() {
  mat4 modelMatrix;

  vec4 position;
  vec3 normal = vec3(0.0);
  vec3 tangent = vec3(0.0);

  {{input}}

  vec4 worldPosition = modelMatrix * position;
  gl_Position = uViewProjectionMatrix * worldPosition;

  {{end}}
}`,fragment:`#version 300 es
out vec4 fragColor;

{{header}}

void main() {
    fragColor = vec4(0.);
}`}},$e=class extends wt{constructor(e){let t=et();t.depthTest=!0,t.culling=!0,t.clockwiseFrontFace=!0,t.blend=!1,super({renderer:e.renderer,name:"shadow",description:"Renders shadow-casting scene geometry into each light shadow map.",bit:C.SHADOW,shadowMapHandle:e.shadowMapHandle,descriptor:{shaderDescriptor:{bitsGl:[Pe,$t],template:Zr,includeGlobal:!1},state:t}})}_applyZRangeFix=!1;render(e){let{view3d:t,lights:r}=e;if(!r.find(n=>n.canCastShadow))return;this._bindShadowSource(t,this.renderTarget.depthStencilTexture),this.pipe.renderer.colorMask.setMask(0);let o=this.pipe.renderer.material3d.batcher,a=e.globalBindGroup,i=r.some(n=>n.castShadow&&n._gpuShadowData&&n._shadowDataIndex>=0);for(let n of t._meshBatches){if(!n.renderData._worldVisible)continue;let s=n.drawLists[this.bit];if(!s)continue;let l=s.view;l.count===0||!i||s.nextBuild(t._updateTick)&&(s.claimDrawBuilt(),o.build({renderables:l,list:s,globalBindGroup:a,passBit:this.bit,bindsMaterial:!1}))}for(let n of r){if(!ft(n))continue;let s=ht(n);for(let l=0;l<s;l++){let u=this._cascadeSlot(n,l);if(!u.needsRender)continue;let m=u.cameraData.frustum;this.pipe.renderer.renderTarget.bind({target:this.renderTarget,clear:!0,layer:n._shadowDataIndex+l});for(let f of t._meshBatches){if(!f.renderData._worldVisible)continue;let d=f.drawLists[this.bit];!d||d.view.count===0||(a.setResource(f.storeBuffer.texture.source,"uMeshStoreTexture"),d.glData.indexTexture&&a.setResource(d.glData.indexTexture.texture.source,"uRenderInstanceTexture"),o.draw(this.pipe.renderer,d,f,m,u.cameraData))}}this._completeShadowUpdate(n)}this.pipe.renderer.colorMask.setMask(15),e.activeTarget=null}};var eo=13421772,pr=new Le,fr=class{static extension={type:[L.WebGLPipes],name:"view3d"};renderer;_brdfLutTexture;_destroyed=!1;_colorOutputDraw=null;_iblEnvironmentMap=new Map;_onEnvironmentDestroy=e=>{this._iblEnvironmentMap.get(e)?.source.unload(),this._iblEnvironmentMap.delete(e)};_viewport=new Oe;_sortForwardByDistance=(e,t,r)=>{t.isUserBatch?_t(e,r,t.storeBuffer.data,t.renderData.worldTransform):yt(e,r)};_forwardOptions={pipe:this,bit:0,bindsMaterial:!1,camera:null,session:null,alwaysRebuild:!0,sortBatch:void 0};materialStoreBuffer;_morphStoreBuffer=new lt;geometryDataStoreBuffer=new nt;atlasPool=Zt.from({rebaseIndices:!0});_managedViews;constructor(e){this.renderer=e,this._managedViews=new Qt(e),e.runners.contextChange.add(this)}contextChange(){this.materialStoreBuffer??=new st({alignment:this.renderer.limits.minUniformBufferOffsetAlignment,rendererType:this.renderer.type})}createShadowPass(e){return new $e({renderer:this.renderer,shadowMapHandle:e.shadowMapHandle})}prepareForward(e,t){}renderForward(e,t){let r=this._forwardOptions;r.bit=e.bit,r.bindsMaterial=e.bindsMaterial,r.camera=e.camera,r.session=t,r.alwaysRebuild=!Tt(e),r.sortBatch=e.sort==="distance"?this._sortForwardByDistance:void 0,Me(r),r.camera=null,r.session=null}renderGeometry(e,t,r){this.renderer.encoder.draw({geometry:e,shader:t,state:r})}setViewport(e){this.renderer.gl.viewport(e.x,e.y,e.width,e.height)}_depthClearState=null;clearDepth(e){if(!this._depthClearState){let o=new Ee;o.depthMask=!0,o.depthTest=!1,o.culling=!1,o.blend=!1,this._depthClearState=o}let t=this.renderer.gl,r=e.activeViewport;this.renderer.state.set(this._depthClearState),t.enable(t.SCISSOR_TEST),t.scissor(r.x,r.y,r.width,r.height),this.renderer.renderTarget.clear(this.renderer.renderTarget.renderTarget,te.DEPTH),t.disable(t.SCISSOR_TEST)}copyColor(e,t,r){let{target:o,viewport:a}=e;if(!o.colorTexture)return;let i=t.frame,n=t.source.resolution;this.renderer.renderTarget.copyToTexture(o,t,{x:a.x,y:a.y},{width:a.width,height:a.height},{x:Math.round(i.x*n),y:Math.round(i.y*n)}),r.activeTarget=null}outputColor(e,t,r,o){let{target:a}=e;if(!a.colorTexture)return;let i=this.renderer.renderTarget;(this._colorOutputDraw??=new vt(this.renderer)).draw(this,e,t,o),i.finishRenderPass(),r.activeTarget=null}generateMips(e,t){let r=t.view3d._graph.getTexture(e,t).source;this.renderer.renderTarget.bind({target:t.defaultTarget,clear:te.NONE}),t.activeTarget=null,r.updateMipmaps()}resolveColor(){this.renderer.renderTarget.finishRenderPass()}copyDepth(e,t,r){let{target:o,viewport:a}=e;o.depthStencilTexture&&(this.renderer.renderTarget.copyDepthTexture(o,t,{x:a.x,y:a.y},{width:a.width,height:a.height},{x:0,y:0}),r.activeTarget=null)}validateRenderable(){return!1}addRenderable(e,t){this.renderer.renderPipes.batch.break(t),t.add(e)}updateRenderable(){}execute(e){if(!e.isRenderable)return;let t=E(e,this.renderer),r=this.renderer.renderTarget.renderTarget;e._ensureInitialized(this.renderer,t,r.colorTexture.source.resolution),this._managedViews.track(e);let o=e.environment;o&&(this._brdfLutTexture||=xt({renderer:this.renderer}),t.globalBindGroup.setResource(this._brdfLutTexture.source,"uBrdfLutTexture"));let a=this._prefilteredEnvironment(o);t.globalBindGroup.setResource(a,"uEnvironmentTexture"),t.globalUniformGroup.uniforms.uEnvironmentMaxMipLevel=a.mipLevelCount-1;let i=e.lights;if(e._meshSlots.count===0&&e._meshBatches.length===1)return;let n={view3d:e,lights:i,defaultTarget:r,defaultFrontFaceInverted:!1,activeTarget:null,needsDepthClear:!0,viewport:this._viewport,activeViewport:this._viewport,globalBindGroup:t.globalBindGroup,globalUniformGroup:t.globalUniformGroup,renderer:this.renderer};er(e,this,n)&&(t.globalBindGroup.setResource(e._bonePit.texture.source,"uBonePitTexture"),t.globalBindGroup.setResource(this._morphStoreBuffer.texture.source,"uMorphTexture"),t.globalBindGroup.setResource(this.geometryDataStoreBuffer.texture.source,"uGeometryTexture"),this.atlasPool.update(),this.materialStoreBuffer.update(),this.geometryDataStoreBuffer.update(),dt(this.atlasPool,this.materialStoreBuffer,t,this._morphStoreBuffer)&&e._invalidateDrawCaches(),t.globalBindGroup.setResource(this.materialStoreBuffer.texture.source,"uMaterialStorage"),this.prepareView(n),e._graph.run(n))}destroy(){if(!this._destroyed){this._destroyed=!0,this._managedViews.destroy(),this._colorOutputDraw?.destroy(),this._colorOutputDraw=null,this._brdfLutTexture?.destroy(!0),this._brdfLutTexture=void 0;for(let[e,t]of this._iblEnvironmentMap)e.off("destroy",this._onEnvironmentDestroy),t.destroy(!0);this._iblEnvironmentMap=null,this.renderer.runners.contextChange.remove(this),this.materialStoreBuffer.destroy(),this.materialStoreBuffer=null,this._morphStoreBuffer.destroy(),this.geometryDataStoreBuffer.destroy(),this._depthClearState=null}}_prefilteredEnvironment(e){if(!(e instanceof W)||e.source.destroyed)return V.source;let t=this._iblEnvironmentMap.get(e.source);return t||(t=it({renderer:this.renderer,sourceTexture:e}),this._iblEnvironmentMap.set(e.source,t),e.source.once("destroy",this._onEnvironmentDestroy)),t.source}prepareView(e){let{view3d:t,lights:r}=e;this.renderer.lighting3d.update(t,r),this._updateGlobalUniforms(t)}_updateGlobalUniforms(e){let{fog:t}=e,r=E(e,this.renderer),o=r.globalUniformGroup.uniforms;if(o.uTime=performance.now()/1e3,o.uExposure=e.exposure,o.uDisplayExposure=Math.pow(e.exposure,1/2.2),t){pr.setValue(t.color??eo),tt(o.uFogColor,0,pr,e.exposure);let a=o.uFogParams;a[0]=t.near||0,a[1]=t.far||99999999,a[2]=t.density||0}r.globalUniformGroup.update()}};Ie.add(rr,dr,fr);export{jr as GL_STATE_KEY_RANGE,rr as LightingSystemGl,dr as MaterialSystemGl,Be as Mesh3DBatcherGl,$e as ShadowRenderPassGl,fr as View3DPipeGl,N as WGSL_TO_GLSL_BINDING_TYPE,$ as WGSL_TO_GLSL_TYPE,U as compileGlslSource,Z as createTexturesPluginGl,k as generateGlslStructAccessor,E as getGlobalGlData,A as globalBitGl,de as glslAttributesPlugin,fe as glslBindingsPlugin,he as glslFragmentOutputsPlugin,ge as glslGroupMapPlugin,xe as glslHeadersPlugin,be as glslInterStagePlugin,Se as glslOverridesPlugin,ve as glslPrecisionPlugin,Te as glslStageSlotsPlugin,we as instanceAccessPluginGl,R as mat2ColumnMember,ye as materialTextureAccessPluginGl,Ge as materialUniformAccessPluginGl,le as morphTargetBitGl,ue as morphTargetNormalBitGl,De as packGlBatchKey,Me as renderForwardBatchesGl,me as shadowBitsGl,Pe as shadowGlobalBitGl,F as skinningBitGl,X as uniformBlockInstanceName};
