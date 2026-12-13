import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { TransformControls } from "three/addons/controls/TransformControls.js";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { OBJLoader } from "three/addons/loaders/OBJLoader.js";
import { GLTFExporter } from "three/addons/exporters/GLTFExporter.js";
import type { Ctx } from "../App";

/** Scene Builder, phase 1: import GLB/OBJ, add shapes and lights, move/rotate/scale (W/E/R),
 *  shadows, save/open scenes (.glb in D:\ATLAS\projects\scenes - the same file opens in Blender or Unreal).
 *  Only objects inside `content` are saved; the grid, floor shadow, studio lights and gizmos are editor-only. */
type Mode = "translate" | "rotate" | "scale";
interface SceneFile { name: string; bytes: number; modified: string }

class Editor {
  renderer: THREE.WebGLRenderer; scene = new THREE.Scene(); camera: THREE.PerspectiveCamera;
  orbit: OrbitControls; gizmo: TransformControls; content = new THREE.Group();
  selected: THREE.Object3D | null = null; onChange: () => void = () => {};
  private ray = new THREE.Raycaster(); private down = new THREE.Vector2(); private ro: ResizeObserver;

  constructor(private host: HTMLElement) {
    this.renderer = new THREE.WebGLRenderer({ antialias: true });
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
    this.renderer.shadowMap.enabled = true; this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    host.appendChild(this.renderer.domElement);
    this.scene.background = new THREE.Color(0x081522);
    this.camera = new THREE.PerspectiveCamera(50, 1, 0.05, 2000); this.camera.position.set(6, 4.5, 8);
    // Editor-only studio: grid, shadow-catching floor, soft sky light and a key light with shadows.
    this.scene.add(new THREE.GridHelper(40, 40, 0x52c9f5, 0x24384b));
    const floor = new THREE.Mesh(new THREE.PlaneGeometry(200, 200), new THREE.ShadowMaterial({ opacity: 0.35 }));
    floor.rotation.x = -Math.PI / 2; floor.receiveShadow = true; this.scene.add(floor);
    this.scene.add(new THREE.HemisphereLight(0xbceeff, 0x182431, 1.4));
    const key = new THREE.DirectionalLight(0xffffff, 2.2); key.position.set(8, 14, 6); key.castShadow = true;
    key.shadow.mapSize.set(2048, 2048); Object.assign(key.shadow.camera, { left: -20, right: 20, top: 20, bottom: -20 });
    this.scene.add(key);
    this.content.name = "ATLAS scene"; this.scene.add(this.content);
    this.orbit = new OrbitControls(this.camera, this.renderer.domElement); this.orbit.target.set(0, 1, 0); this.orbit.update();
    this.orbit.addEventListener("change", () => this.render());
    this.gizmo = new TransformControls(this.camera, this.renderer.domElement);
    this.gizmo.addEventListener("change", () => this.render());
    this.gizmo.addEventListener("dragging-changed", (e) => { this.orbit.enabled = !e.value; if (!e.value) this.onChange() });
    this.scene.add(this.gizmo.getHelper());
    const el = this.renderer.domElement;
    el.addEventListener("pointerdown", (e) => this.down.set(e.clientX, e.clientY));
    el.addEventListener("pointerup", (e) => { if (Math.hypot(e.clientX - this.down.x, e.clientY - this.down.y) < 4) this.pick(e) });
    this.ro = new ResizeObserver(() => this.resize()); this.ro.observe(host); this.resize();
  }
  resize() {
    const w = this.host.clientWidth, h = this.host.clientHeight; if (!w || !h) return;
    this.renderer.setSize(w, h); this.camera.aspect = w / h; this.camera.updateProjectionMatrix(); this.render();
  }
  render() { this.renderer.render(this.scene, this.camera) }
  dispose() { this.ro.disconnect(); this.gizmo.dispose(); this.orbit.dispose(); this.renderer.dispose(); this.renderer.domElement.remove() }

  /** The top-level object under `content` that a clicked mesh belongs to. */
  private root(o: THREE.Object3D | null) { while (o && o.parent && o.parent !== this.content) o = o.parent; return o && o.parent === this.content ? o : null }
  pick(e: PointerEvent) {
    if (this.gizmo.dragging) return;
    const r = this.renderer.domElement.getBoundingClientRect();
    this.ray.setFromCamera(new THREE.Vector2(((e.clientX - r.left) / r.width) * 2 - 1, -((e.clientY - r.top) / r.height) * 2 + 1), this.camera);
    const hit = this.ray.intersectObjects(this.content.children, true)[0];
    this.select(hit ? this.root(hit.object) : null);
  }
  select(o: THREE.Object3D | null) { this.selected = o; o ? this.gizmo.attach(o) : this.gizmo.detach(); this.render(); this.onChange() }

  /** Shadows on, sits on the floor, and is framed by the camera if it's big. */
  place(o: THREE.Object3D, name: string) {
    o.name = o.name || name;
    o.traverse((c) => { if ((c as THREE.Mesh).isMesh) { c.castShadow = true; c.receiveShadow = true } });
    const box = new THREE.Box3().setFromObject(o);
    if (!box.isEmpty()) {
      const c = box.getCenter(new THREE.Vector3()); o.position.x -= c.x; o.position.z -= c.z; o.position.y -= box.min.y;
      // Line new things up to the right of what's already there instead of stacking them inside each other.
      const all = new THREE.Box3().setFromObject(this.content);
      if (!all.isEmpty()) o.position.x += all.max.x + (box.max.x - box.min.x) / 2 + 0.5;
    }
    this.content.add(o); this.select(o); this.frame(null);
  }
  frame(o: THREE.Object3D | null = this.selected) {
    const box = new THREE.Box3().setFromObject(o ?? this.content); if (box.isEmpty()) return;
    const size = box.getSize(new THREE.Vector3()).length() || 1, c = box.getCenter(new THREE.Vector3());
    const dir = this.camera.position.clone().sub(this.orbit.target).normalize();
    this.orbit.target.copy(c); this.camera.position.copy(c).addScaledVector(dir, size * 1.4 + 1);
    this.camera.near = Math.max(0.01, size / 1000); this.camera.far = Math.max(2000, size * 20); this.camera.updateProjectionMatrix();
    this.orbit.update();
  }
  addShape(kind: "cube" | "sphere" | "cylinder" | "plane") {
    const geo = { cube: () => new THREE.BoxGeometry(1, 1, 1), sphere: () => new THREE.SphereGeometry(0.6, 48, 24),
      cylinder: () => new THREE.CylinderGeometry(0.5, 0.5, 1.2, 48), plane: () => new THREE.PlaneGeometry(4, 4).rotateX(-Math.PI / 2) }[kind]();
    const m = new THREE.Mesh(geo, new THREE.MeshStandardMaterial({ color: 0xbceeff, roughness: 0.45, metalness: 0.1 }));
    this.place(m, kind[0].toUpperCase() + kind.slice(1));
  }
  addLight() {
    const l = new THREE.PointLight(0xffd8a8, 30, 0, 2); l.castShadow = true; l.name = "Light";
    // Above the middle of the scene, so it lights what's there and stays in view.
    const all = new THREE.Box3().setFromObject(this.content);
    if (all.isEmpty()) l.position.set(0, 3, 0);
    else { const c = all.getCenter(new THREE.Vector3()); l.position.set(c.x, all.max.y + 2, c.z) }
    this.content.add(this.lightBulb(l)); this.select(l); this.frame(null);
  }
  /** A small glowing ball so a light can be clicked; hidden while saving (onlyVisible), so it isn't exported. */
  lightBulb(l: THREE.Light) {
    if (!l.children.some((c) => c.userData.editorOnly)) {
      const b = new THREE.Mesh(new THREE.SphereGeometry(0.15, 16, 8), new THREE.MeshBasicMaterial({ color: 0xffe2a8 }));
      b.userData.editorOnly = true; l.add(b);
    }
    return l;
  }
  remove() { const o = this.selected; if (!o) return; this.select(null); this.content.remove(o); this.render() }
  duplicate() { const o = this.selected; if (!o) return; const c = o.clone(); c.position.x += 1; c.name = o.name + " copy"; this.content.add(c); this.select(c) }
  clear() { this.select(null); this.content.clear(); this.render() }

  async importFile(f: File) {
    const ext = f.name.split(".").pop()?.toLowerCase(), base = f.name.replace(/\.[^.]+$/, "");
    if (ext === "obj") { this.place(new OBJLoader().parse(await f.text()), base); return }
    if (ext !== "glb" && ext !== "gltf") throw new Error("Use a .glb, .gltf or .obj file");
    const gltf = await new GLTFLoader().parseAsync(await f.arrayBuffer(), "");
    this.place(gltf.scene, base);
  }
  async exportGlb(): Promise<ArrayBuffer> {
    this.gizmo.detach();
    const helpers: THREE.Object3D[] = []; this.content.traverse((o) => { if (o.userData.editorOnly) { helpers.push(o); o.visible = false } });
    try { return (await new GLTFExporter().parseAsync(this.content, { binary: true, onlyVisible: true })) as ArrayBuffer }
    finally { helpers.forEach((o) => (o.visible = true)); if (this.selected) this.gizmo.attach(this.selected) }
  }
  async load(buf: ArrayBuffer) {
    const gltf = await new GLTFLoader().parseAsync(buf, "");
    this.clear();
    // Saved scenes have one root group ("ATLAS scene"); its children are the objects.
    const root = gltf.scene.children.length === 1 && gltf.scene.children[0].children.length ? gltf.scene.children[0] : gltf.scene;
    [...root.children].forEach((o) => {
      o.traverse((c) => { if ((c as THREE.Mesh).isMesh) { c.castShadow = true; c.receiveShadow = true } if ((c as THREE.Light).isLight) { (c as THREE.Light).castShadow = true } });
      this.content.add(o);
      o.traverse((c) => { if ((c as THREE.PointLight).isPointLight || (c as THREE.SpotLight).isSpotLight) this.lightBulb(c as THREE.Light) });
    });
    this.frame(null); this.onChange();
  }
}

export function SceneBuilder(c: Ctx) {
  const host = useRef<HTMLDivElement>(null), ed = useRef<Editor | null>(null), file = useRef<HTMLInputElement>(null);
  const [mode, setMode] = useState<Mode>("translate");
  const [name, setName] = useState("My scene");
  const [scenes, setScenes] = useState<SceneFile[]>([]);
  const [, bump] = useState(0);
  const [busy, setBusy] = useState(false);
  const list = () => invoke<SceneFile[]>("scene_list").then(setScenes).catch(() => {});

  useEffect(() => {
    const e = new Editor(host.current!); ed.current = e; e.onChange = () => bump((n) => n + 1); list();
    const key = (ev: KeyboardEvent) => {
      // Typing in a box shouldn't move objects. (The target can be the window/document, which have no closest().)
      if (ev.target instanceof Element && ev.target.closest("input,textarea,select")) return;
      const k = ev.key.toLowerCase();
      if (ev.ctrlKey && k === "s") { ev.preventDefault(); save() }
      else if (ev.ctrlKey && k === "d") { ev.preventDefault(); e.duplicate() }
      else if (k === "w" || k === "e" || k === "r") { const m = ({ w: "translate", e: "rotate", r: "scale" } as const)[k]; e.gizmo.setMode(m); setMode(m) }
      else if (k === "delete" || k === "backspace") e.remove();
      else if (k === "f") e.frame();
      else if (k === "escape") e.select(null);
    };
    addEventListener("keydown", key);
    return () => { removeEventListener("keydown", key); e.dispose(); ed.current = null };
  }, []);

  const setGizmo = (m: Mode) => { ed.current?.gizmo.setMode(m); setMode(m) };
  async function save() {
    const e = ed.current; if (!e || busy) return;
    if (!e.content.children.length) { c.toast("Nothing to save yet"); return }
    setBusy(true);
    try {
      const glb = await e.exportGlb();
      const path = await invoke<string>("scene_save", new Uint8Array(glb), { headers: { "x-scene-name": name || "scene" } });
      c.toast(`Saved ${path}`); list();
    } catch (err) { c.toast(`Couldn't save: ${err}`) } finally { setBusy(false) }
  }
  async function open(n: string) {
    if (!n || !ed.current) return; setBusy(true);
    try { await ed.current.load(await invoke<ArrayBuffer>("scene_load", { name: n })); setName(n) }
    catch (err) { c.toast(`Couldn't open: ${err}`) } finally { setBusy(false) }
  }
  async function importFiles(files: FileList | null) {
    for (const f of Array.from(files ?? [])) {
      try { setBusy(true); await ed.current?.importFile(f) } catch (err) { c.toast(`Couldn't import ${f.name}: ${err}`) } finally { setBusy(false) }
    }
    if (file.current) file.current.value = "";
  }
  const sel = ed.current?.selected;
  const count = ed.current?.content.children.length ?? 0;

  return (
    <div className="scene" onDragOver={(ev) => ev.preventDefault()} onDrop={(ev) => { ev.preventDefault(); importFiles(ev.dataTransfer.files) }}>
      <div ref={host} className="scene-view" />
      <div className="scene-bar glass">
        <button className="btn sm" onClick={() => file.current?.click()} disabled={busy}>Import</button>
        <input ref={file} type="file" accept=".glb,.gltf,.obj" multiple hidden onChange={(ev) => importFiles(ev.target.files)} />
        <select aria-label="Add" value="" onChange={(ev) => { const v = ev.target.value; v === "light" ? ed.current?.addLight() : v && ed.current?.addShape(v as "cube"); ev.target.value = "" }}>
          <option value="">Add…</option><option value="cube">Cube</option><option value="sphere">Sphere</option>
          <option value="cylinder">Cylinder</option><option value="plane">Plane</option><option value="light">Light</option>
        </select>
        <span className="seg">{(["translate", "rotate", "scale"] as Mode[]).map((m, i) => (
          <button key={m} className={mode === m ? "on" : ""} onClick={() => setGizmo(m)} title={`${"WER"[i]} key`}>{["Move", "Rotate", "Scale"][i]}</button>))}</span>
        <i className="sep" />
        <input className="scene-name" value={name} onChange={(ev) => setName(ev.target.value)} aria-label="Scene name" />
        <button className="btn sm primary" onClick={save} disabled={busy}>Save</button>
        <select aria-label="Open scene" value="" onChange={(ev) => open(ev.target.value)} disabled={!scenes.length}>
          <option value="">{scenes.length ? "Open…" : "No saved scenes"}</option>
          {scenes.map((s) => <option key={s.name} value={s.name}>{s.name} · {Math.max(1, Math.round(s.bytes / 1024))} KB</option>)}
        </select>
      </div>
      <div className="scene-foot">{sel ? `${sel.name || "Object"} selected · Delete removes · Ctrl+D duplicates · F frames` : count ? `${count} object${count > 1 ? "s" : ""} · click one to edit` : "Import a .glb/.obj (or drop it here), or Add a shape"}</div>
    </div>
  );
}
