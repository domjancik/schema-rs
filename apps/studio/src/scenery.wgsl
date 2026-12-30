struct Material { base:vec4f, emission:vec4f, surface:vec4f, extra:vec4f }
@group(1) @binding(0) var<uniform> mat: Material;
@group(1) @binding(1) var samp: sampler;
@group(1) @binding(2) var albedo: texture_2d<f32>;
@group(1) @binding(3) var rough: texture_2d<f32>;
@group(1) @binding(4) var glow: texture_2d<f32>;
@group(1) @binding(5) var normals: texture_2d<f32>;
@group(1) @binding(6) var occlusion: texture_2d<f32>;
// Alpha tests in camera and shadow views must agree. Opaque materials use
// cutoff -1, and blended materials are omitted from the depth pass.
fn hidden(alpha: f32, front: bool) -> bool {
    return alpha < mat.surface.z || (!front && mat.extra.z == 0.);
}
struct ShadowOut {
    @builtin(position) pos:vec4f,
    @location(0) uv:vec2f,
    @location(1) alpha:f32,
}
struct Placement {
    @location(4) x:vec4f, @location(5) y:vec4f,
    @location(6) z:vec4f, @location(7) origin:vec4f,
}
fn placed(t:Placement,p:vec3f)->vec4f{
    return mat4x4f(t.x,t.y,t.z,t.origin)*vec4f(p,1.);
}
@group(0) @binding(3) var<uniform> shadow_projection:mat4x4f;
@vertex fn project_shadow(t:Placement, @location(0) p:vec3f,
                          @location(2) uv:vec2f, @location(3) c:vec4f)->ShadowOut {
    return ShadowOut(shadow_projection*placed(t,p),uv,c.a*mat.base.a);
}
@fragment fn cutout(i:ShadowOut,@builtin(front_facing) front:bool) {
    var alpha=i.alpha;
    if (mat.surface.z >= 0. && (u32(mat.extra.w) & 1u) != 0u) {
        alpha *= textureSampleLevel(albedo,samp,i.uv,0.).a;
    }
    if (hidden(alpha,front)) { discard; }
}
struct Out { @builtin(position) pos:vec4f, @location(0) world:vec3f, @location(1) n:vec3f, @location(2) uv:vec2f, @location(3) color:vec4f }
fn placed_normal(t:Placement,n:vec3f)->vec3f{
  // Scene rejects shear. Dividing each axis by its squared length gives
  // the inverse transpose for rotations and nonuniform scale.
  let normal=t.x.xyz*(n.x/dot(t.x.xyz,t.x.xyz))+
             t.y.xyz*(n.y/dot(t.y.xyz,t.y.xyz))+
             t.z.xyz*(n.z/dot(t.z.xyz,t.z.xyz));
  return normal*inverseSqrt(max(dot(normal,normal),1e-30));
}
@vertex fn vs(t:Placement,@location(0) p:vec3f,@location(1) n:vec3f,@location(2) uv:vec2f,@location(3) c:vec4f)->Out{
  let world=placed(t,p);
  return Out(cam.vp*world,world.xyz,placed_normal(t,n),uv,c);
}
// Editing modes need only a camera. No material or light bindings.
@group(0) @binding(4) var<uniform> study_camera: mat4x4f;
struct StudyOut { @builtin(position) pos:vec4f, @location(0) world:vec3f, @location(1) n:vec3f }
@vertex fn study(t:Placement,@location(0) p:vec3f,@location(1) n:vec3f)->StudyOut{
  let world=placed(t,p);
  return StudyOut(study_camera*world,world.xyz,placed_normal(t,n));
}
@fragment fn clay(i:StudyOut)->@location(0) vec4f{
  let face=normalize(cross(dpdy(i.world),dpdx(i.world)));
  let n=select(face,normalize(i.n)*select(-1.,1.,dot(face,i.n)>=0.),dot(i.n,i.n)>0.0001);
  let key=max(0.,dot(n,normalize(vec3f(-.4,.88,.35))));
  let rim=max(0.,dot(n,normalize(vec3f(.6,.25,-.5))));
  return vec4f(vec3f(.21,.25,.32)+key*vec3f(.58,.56,.51)+rim*vec3f(.12,.15,.18),1.);
}
@fragment fn blueprint(i:StudyOut)->@location(0) vec4f{
  return vec4f(vec3f(.075,.125,.18)+abs(i.n.y)*vec3f(.025,.05,.06),1.);
}
@vertex fn outline_edge(t:Placement,@location(0) p:vec3f)->@builtin(position) vec4f{
  var clip=study_camera*placed(t,p);
  clip.z-=0.00003*clip.w;
  return clip;
}
@fragment fn ink_edge()->@location(0) vec4f{
  return vec4f(.42,.76,.82,1.);
}
@fragment fn fs(i:Out,@builtin(front_facing) front:bool)->@location(0) vec4f{
  let maps = u32(mat.extra.w);
  var tex = vec4f(1.);
  if ((maps & 1u) != 0u) { tex=textureSample(albedo,samp,i.uv); }
  let base=mat.base*i.color*vec4f(pow(tex.rgb,vec3f(2.2)),tex.a);
  var mr=mat.surface.xy;
  var em=mat.emission.xyz;
  var bump=vec3f(1.);
  var ao=1.;
  if ((maps & 2u) != 0u) { mr*=textureSample(rough,samp,i.uv).bg; }
  if ((maps & 4u) != 0u) { em*=pow(textureSample(glow,samp,i.uv).rgb,vec3f(2.2)); }
  if ((maps & 8u) != 0u) { bump=textureSample(normals,samp,i.uv).xyz*2.-1.; }
  if ((maps & 16u) != 0u) { ao=mix(1.,textureSample(occlusion,samp,i.uv).r,mat.extra.y); }
  let dx=dpdx(i.world);let dy=dpdy(i.world);let u=dpdx(i.uv);let v=dpdy(i.uv);
  if (hidden(base.a,front)){discard;}
  var n=normalize(select(cross(dy,dx),i.n*select(-1.,1.,front),dot(i.n,i.n)>0.0001));
  let det=u.x*v.y-u.y*v.x;
  if(mat.extra.x>0. && abs(det)>1e-10){
    let t=normalize((dx*v.y-dy*u.y)/det);
    let b=normalize((dy*u.x-dx*v.x)/det);
    n=normalize(n*bump.z+(t*bump.x+b*bump.y)*mat.extra.x);
  }
  let l=normalize(vec3f(-.38,.86,.48));
  let h=normalize(l+normalize(cam.eye.xyz-i.world*cam.eye.w));
  let spec=pow(max(0.,dot(h,n)),mix(100.,3.,mr.y))*(1.-.77*mr.y);
  let diffuse=base.rgb*(.22+.14*n.y+.55*max(0.,dot(n,l)))*(1.-.42*mr.x);
  var rgb = base.rgb;
  if (mat.emission.w == 0.) {
    let transmission=select(0.,.18,mat.surface.z>=0. && mat.extra.z>0.);
    let reflected = base.rgb * illumination(i.world,n,transmission) * (1. - 0.42 * mr.x);
    let sky = (diffuse+spec*mix(vec3f(.04),base.rgb,mr.x))*cam.counts.y;
    return vec4f(exposed((sky+reflected)*ao+em),select(1.,base.a,mat.surface.w>0.));
  }
  return vec4f(pow(max(rgb,vec3f(0.)),vec3f(1./2.2)),select(1.,base.a,mat.surface.w>0.));
}
