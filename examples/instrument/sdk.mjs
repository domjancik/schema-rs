// One accepted snapshot per connection. Keep one pending sample per gesture.
export function instrument(host, token, transport = fetch) {
  const url = new URL(host);
  if (!/^https?:$/.test(url.protocol) || url.username || url.password ||
      url.search || url.hash || url.pathname !== "/" || !token) {
    throw new Error("Provide a host origin and a scoped token");
  }
  const endpoint = new URL("/api/remote/instruments", url);
  const same = (a,b) => a.instance === b.instance && a.parameter === b.parameter;
  const listeners = new Map();
  let state, draft, pending, timer, polling, read, down;

  function refresh() {
    if (read) return read;
    const job = request().finally(() => { if (read === job) read = undefined; });
    read = job;
    return job;
  }
  async function request(body) {
    if (body && read) await read;
    if (!body && down) throw new Error("Release the current button first");
    if (pending || (draft && !body?.sequence)) throw new Error("Finish the current interaction first");
    const controller = pending = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 5000);
    try {
      const headers = {"X-Schema-Token": token};
      if (body) headers["Content-Type"] = "application/json";
      const response = await transport(endpoint, {
        method: body ? "POST" : "GET", headers, body: JSON.stringify(body),
        credentials: "omit", redirect: "error", cache: "no-store", signal: controller.signal,
      });
      if (!response.ok) {
        const data = await response.json().catch(() => ({}));
        throw Object.assign(new Error(data.error || response.statusText), {status:response.status});
      }
      const next = await response.json();
      controller.signal.throwIfAborted();
      if (!Number.isSafeInteger(next.revision) || !Array.isArray(next.parameters) ||
          !Array.isArray(next.actions)) throw new Error("Invalid instrument snapshot");
      state = next;
    } catch (error) {
      if (pending === controller) state = undefined;
      throw error;
    } finally {
      clearTimeout(timeout);
      if (pending === controller) pending = undefined;
    }
    const result = structuredClone(state);
    for (const listener of listeners.keys()) listener(structuredClone(result));
    return result;
  }

  function check(target) {
    if (!state || (pending && !read) || draft || down) throw new Error("Read a current snapshot first");
    if (!state.parameters.some(p => same(p.reference,target) && p.writable)) {
      throw new Error("Target unavailable");
    }
    return state.revision;
  }
  function release() {
    clearInterval(timer);
    draft = undefined;
  }
  function widgetRevision(id) {
    if (!Number.isSafeInteger(id) || id<1 || state?.scope !== "surface" ||
        draft || down || (pending && !read)) throw new Error("Widget unavailable");
    return state.revision;
  }
  function valid(d,v) {
    return d.widget === undefined ? Number.isFinite(v) :
      Array.isArray(v) && v.length===2 && v.every(x=>Number.isFinite(x)&&x>=0&&x<=1);
  }
  async function widgetEvent(d,event,position) {
    if (read) await read;
    const seq = sequence();
    const start_sequence = d.id;
    if (start_sequence === undefined) d.id = seq;
    return request({action:"widget",event,widget:d.widget,position,sequence:seq,start_sequence,
      expected_revision:d.revision});
  }
  function sample(d,action,value) {
    if (d.widget !== undefined) return widgetEvent(d,action,value);

    return request({action, value, sequence:state.next_sequence,
      target:d.target, expected_revision:d.revision});
  }
  async function update(value) {
    const d = draft;
    if (!d || d.closing || !valid(d,value)) throw new Error("Invalid gesture");
    d.latest = d.value = structuredClone(value);
    if (!d.running) {
      d.running = (async () => {
        let result;
        try {
          while (draft === d && !d.closing && d.latest !== undefined) {
            const wait = (d.sentAt ?? -Infinity) + 16 - performance.now();
            if (wait > 0) await new Promise(resolve => setTimeout(resolve, wait));
            if (draft !== d || d.closing) break;
            d.sentAt = performance.now();
            const next = d.latest;
            d.latest = undefined;
            result = await sample(d,d.started ? "update" : "begin",next);
            d.started = true;
          }
          return result;
        } catch(error) {
          if (draft === d) release();
          throw error;
        } finally { d.running = undefined; }
      })();
    }
    return d.running;
  }
  async function finish(action,value) {
    const d = draft;
    if (!d && action === "cancel") return;
    if (!d || d.closing) throw new Error("No active gesture");
    d.closing = true;
    clearInterval(timer);
    if (d.running) await d.running;
    if (draft !== d) return;
    release();
    if (!d.started && d.widget !== undefined) {
      if (action==="cancel") return;
      if (!valid(d,value)) throw new Error("Invalid position");
      await sample(d,"begin",value);
      return sample(d,"end",value);
    }
    if (!d.started) return action === "end" ? set(d.target,value) : undefined;
    if (action === "end" && !valid(d,value)) {
      await sample(d,"cancel");
      throw new Error("Expected a finite value");
    }
    return sample(d,action,value);
  }
  async function set(target,value) {
    if (!Number.isFinite(value)) throw new Error("Expected a finite value");
    return request({expected_revision:check(target),action:"set",target,value});
  }
  function sequence() {
    if (!Number.isSafeInteger(state?.next_sequence)) throw new Error("Refresh the instrument session");
    return state.next_sequence;
  }
  async function setTyped(target,value) {
    if (read) await read;
    return request({expected_revision:check(target),action:"set_typed",sequence:sequence(),target,value});
  }
  function clearPress(d) {
    clearInterval(d.timer);
    if (down === d) down = undefined;
  }
  function edge(d,action) {
    if (d.widget !== undefined) return widgetEvent(d,action);
    return request({action,target:d.target,press_sequence:d.id,sequence:sequence(),
      expected_revision:state.revision});
  }
  async function press(target,button,widget) {
    const revision = widget===undefined ? check(target) : widgetRevision(widget);
    const d = down = {widget,revision,target:structuredClone(target),button:structuredClone(button)};
    d.running = (async () => {
      if (read) await read;
      if (down !== d) return;
      if (widget===undefined) d.id = sequence();
      const accepted = widget!==undefined ? await widgetEvent(d,"press") : await request({action:"press",target:d.target,button:d.button,
        expected_revision:revision,sequence:d.id});
      if (down === d && !d.closing) {
        d.timer = setInterval(() => {
          if (down !== d || d.running || d.closing) return;
          d.running = edge(d,"heartbeat").catch(error => {
            clearPress(d);
            for (const stop of listeners.values()) stop.onError(error);
          }).finally(() => { d.running = undefined; });
        },500);
      }
      return accepted;
    })();
    try { return await d.running; }
    catch (error) { clearPress(d); throw error; }
    finally { d.running = undefined; }
  }
  async function up() {
    const d = down;
    if (!d || d.closing) return;
    d.closing = true;
    clearInterval(d.timer);
    try {
      if (d.running) await d.running;
      if (down === d) return await edge(d,"release");
    } finally { clearPress(d); }
  }
  function begin(interaction) {
      draft = interaction;
      timer = setInterval(() => {
        if (draft?.started && !draft.running && !draft.closing) {
          update(draft.value).catch(error => {
            for (const stop of listeners.values()) stop.onError(error);
          });
        }
      },500);
    }
  return {
    refresh, setTyped, press:(target,button)=>press(target,button), release:up,
    pressWidget:id=>press(undefined,undefined,id),
    beginWidget(id) { begin({widget:id,revision:widgetRevision(id)}); },
    updateWidget:update,
    endWidget:position=>finish("end",position),
    subscribe(listener, onError = () => {}, interval = 100) {
      listeners.get(listener)?.();
      const poll = async () => {
        if (pending || draft || down) return;
        try { await refresh(); }
        catch (error) {
          for (const unsubscribe of [...listeners.values()]) {
            if ([401,403].includes(error.status)) unsubscribe();
            unsubscribe.onError(error);
          }
        }
      };
      function stop() {
        if (listeners.get(listener) !== stop) return;
        listeners.delete(listener);
        if (!listeners.size) {
          clearInterval(polling);
          polling = undefined;
        }
      }
      stop.onError = onError;
      listeners.set(listener,stop);
      polling ??= setInterval(poll, Math.max(50,interval));
      poll();
      return stop;
    },
    set,
    async reset(target) {
      const expected_revision = check(target);
      if (!state.actions.some(a => a.action === "reset" && same(a.target,target))) {
        throw new Error("Reset unavailable");
      }
      return request({expected_revision,action:"reset",target});
    },
    begin(target) { begin({target:structuredClone(target),revision:check(target)}); },
    update,
    cancel: () => down ? up() : finish("cancel"),
    end: value => finish("end",value),
    disconnect() {
      for (const stop of listeners.values()) stop();
      release();
      if (down) clearPress(down);
      read = undefined;
      state = undefined;
      pending?.abort();
      pending = undefined;
    },
  };
}
