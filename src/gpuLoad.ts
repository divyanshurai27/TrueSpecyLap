// GPU load for the GPU test: a WebGPU compute shader doing dense arithmetic,
// the same kind of work games and AI apps give a graphics card.
//
// Safety:
// - Work goes out in small batches (~12 ms each), far below the 2 s after which
//   Windows resets a GPU it thinks is stuck. The batch size adapts to the GPU,
//   so a small integrated GPU and a big RTX both run at full load and no more.
// - At most two batches are queued, so stop() takes effect within a few frames.
// - Nothing about the GPU is changed: no clocks, power limits or fan settings.

const SHADER = /* wgsl */ `
@group(0) @binding(0) var<storage, read_write> out: array<vec4<f32>>;

@compute @workgroup_size(256)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
  var a = vec4<f32>(f32(id.x) * 1e-6, 0.1, 0.2, 0.3);
  var b = vec4<f32>(0.9999, 1.0001, 0.9998, 1.0002);
  for (var i = 0u; i < 1024u; i++) {
    a = fma(a, b, vec4<f32>(1e-7));
    b = fma(b, a, vec4<f32>(-1e-7));
  }
  out[id.x % 65536u] = a + b;
}`;

const TARGET_MS = 12;
const MAX_GROUPS = 65535;

export interface GpuLoad {
  /** What the browser engine says about the GPU it picked. */
  description: string;
  /** Resolves with a message if the driver resets the GPU during the test. */
  lost: Promise<string>;
  stop(): void;
}

export async function startGpuLoad(): Promise<GpuLoad> {
  const gpu = (navigator as Navigator & { gpu?: GPU }).gpu;
  if (!gpu) throw new Error("NO_WEBGPU");
  // Ask for the dedicated GPU on laptops that have two.
  const adapter = await gpu.requestAdapter({ powerPreference: "high-performance" });
  if (!adapter) throw new Error("NO_WEBGPU");
  const info = adapter.info;
  const description = [info?.description, info?.vendor].filter(Boolean).join(" · ") || "GPU";
  const device = await adapter.requestDevice();

  let running = true;
  const lost = device.lost.then((l) => (running ? l.message || "The graphics driver reset the GPU." : ""));

  const module = device.createShaderModule({ code: SHADER });
  const pipeline = device.createComputePipeline({ layout: "auto", compute: { module, entryPoint: "main" } });
  const buffer = device.createBuffer({ size: 65536 * 16, usage: GPUBufferUsage.STORAGE });
  const bind = device.createBindGroup({
    layout: pipeline.getBindGroupLayout(0),
    entries: [{ binding: 0, resource: { buffer } }],
  });

  let groups = 64;
  const submit = () => {
    const enc = device.createCommandEncoder();
    const pass = enc.beginComputePass();
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, bind);
    pass.dispatchWorkgroups(groups);
    pass.end();
    device.queue.submit([enc.finish()]);
    return device.queue.onSubmittedWorkDone();
  };

  (async () => {
    let pending = submit();
    let last = performance.now();
    while (running) {
      const next = submit();
      await pending;
      pending = next;
      const now = performance.now();
      const ms = now - last;
      last = now;
      // Grow or shrink the batch towards TARGET_MS, gently.
      const scale = Math.min(2, Math.max(0.5, TARGET_MS / Math.max(ms, 0.1)));
      groups = Math.min(MAX_GROUPS, Math.max(16, Math.round(groups * scale)));
    }
    await pending;
    buffer.destroy();
    device.destroy();
  })().catch(() => {
    running = false;
  });

  return {
    description,
    lost,
    stop: () => {
      running = false;
    },
  };
}
