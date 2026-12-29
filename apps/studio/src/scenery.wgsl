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
@vertex fn project_shadow(@builtin(instance_index) j:u32, @location(0) p:vec3f,
                          @location(2) uv:vec2f, @location(3) c:vec4f)->ShadowOut {
    return ShadowOut(cam.spots[j].vp*vec4f(p,1.),uv,c.a*mat.base.a);
}
@fragment fn cutout(i:ShadowOut,@builtin(front_facing) front:bool) {
    var alpha=i.alpha;
    if (mat.surface.z >= 0.) {
        alpha *= textureSampleLevel(albedo,samp,i.uv,0.).a;
    }
    if (hidden(alpha,front)) { discard; }
}
struct Out { @builtin(position) pos:vec4f, @location(0) world:vec3f, @location(1) n:vec3f, @location(2) uv:vec2f, @location(3) color:vec4f }
@vertex fn vs(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) uv:vec2f,@location(3) c:vec4f)->Out{
  return Out(cam.vp*vec4f(p,1.),p,n,uv,c);
}
@fragment fn fs(i:Out,@builtin(front_facing) front:bool)->@location(0) vec4f{
  let tex=textureSample(albedo,samp,i.uv);
  let base=mat.base*i.color*vec4f(pow(tex.rgb,vec3f(2.2)),tex.a);
  let mr=textureSample(rough,samp,i.uv).bg*mat.surface.xy;
  let em=pow(textureSample(glow,samp,i.uv).rgb,vec3f(2.2))*mat.emission.xyz;
  let bump=textureSample(normals,samp,i.uv).xyz*2.-1.;
  let ao=mix(1.,textureSample(occlusion,samp,i.uv).r,mat.extra.y);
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
