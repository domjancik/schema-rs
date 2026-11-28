(function (global) {
  'use strict';
  function footprint(project, fixture) {
    const stride = fixture.dmx_model ? project.dmx_models[fixture.dmx_model]?.slots.length : {dimmer:1,rgb:3,rgbw:4}[fixture.model];
    return stride * (fixture.pixel_positions?.length ?? 1);
  }
  function capacity(project, output = '') {
    const destinations = project.output?.destinations;
    const config = output ? (destinations && Object.hasOwn(destinations,output) ? destinations[output] : null) : project.output;
    if (output && !config) throw Error('Unknown output destination: ' + output);
    return config?.channels_per_universe ?? 512;
  }
  function spans(project, fixture) {
    const size = capacity(project, fixture.output || '');
    if (![510,512].includes(size) || !Number.isInteger(fixture.address) || fixture.address < 1 || fixture.address > size || !Number.isInteger(fixture.universe) || fixture.universe < 0) throw Error('Select a valid universe and channel 1–' + size);
    let offset = 0, start = fixture.address - 1, universe = fixture.universe;
    const count = footprint(project, fixture), result = [];
    if (!Number.isInteger(count) || count < 0) throw Error('Invalid fixture footprint');
    while (offset < count) {
      if (universe > 32767) throw Error('Fixture exceeds universe 32767');
      const length = Math.min(size - start, count - offset);
      result.push({universe, start, offset, length});
      offset += length; start = 0; universe++;
    }
    return result;
  }
  function usage(project, universe, output = '') {
    const slots = Array(512).fill(null);
    for (const fixture of project.fixtures.filter(f => (f.output || '') === output)) {
      for (const span of spans(project, fixture).filter(s => s.universe === universe))
        slots.fill(fixture, span.start, span.start + span.length);
    }
    return slots;
  }
  function range(project, fixture) {
    const last = spans(project, fixture).at(-1);
    return last ? `U${fixture.universe}:${fixture.address}–U${last.universe}:${last.start + last.length}` : "No DMX channels";
  }
  function patch(project, id, universe, address, output) {
    const source = project.fixtures.find(f => f.id === id);
    if (!source) throw Error('Unknown fixture');
    output ??= source.output || '';
    const moved = {...source, output, universe, address};
    spans(project, moved);
    const target = usage(project, universe, output)[address - 1];
    let fixtures = [moved];
    if (target && target.id !== id) {
      const order = project.fixtures.filter(f => (f.output || '') === output && f.id !== id)
        .sort((a,b) => a.universe - b.universe || a.address - b.address);
      order.splice(order.findIndex(f => f.id === target.id), 0, moved);
      const firstUniverse = Math.min(...order.map(f => f.universe));
      const size = capacity(project, output);
      let offset = 0;
      fixtures = order.map(f => {
        const result = {...f, output, universe:firstUniverse + Math.floor(offset / size), address:offset % size + 1};
        spans(project, result);
        offset += footprint(project, f);
        return result;
      });
    }
    return {type:'batch', commands:fixtures.map(fixture => ({type:'set_fixture',fixture}))};
  }
function level(t,minute){if(!t.enabled)return t.master;const points=t.points||[];if(!points.length)return t.master;const distance=(x)=>((x%1440)+1440)%1440,a=[...points].sort((a,b)=>distance(minute-a.minute)-distance(minute-b.minute))[0],b=[...points].sort((a,b)=>distance(a.minute-minute)-distance(b.minute-minute))[0],span=distance(b.minute-a.minute);return t.master*(a.level+(b.level-a.level)*(span?distance(minute-a.minute)/span:0));}const time=m=>String(Math.floor(m/60)).padStart(2,'0')+':'+String(m%60).padStart(2,'0'),minute=s=>{const[h,m]=s.split(':').map(Number);return h*60+m;};const api = {footprint, capacity, spans, usage, range, patch, level, time, minute};
  global.SchemaOutputCore = api;
  if (typeof module !== 'undefined') module.exports = api;
})(globalThis);
