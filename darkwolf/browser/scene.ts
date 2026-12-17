// WebGL grid behind the accessible, CSS-rendered spatial tab cards.
type Vec3 = [number, number, number];
type Matrix = Float32Array;

function multiply(a: Matrix, b: Matrix): Matrix {
  const out = new Float32Array(16);
  for (let c = 0; c < 4; ++c) {
    for (let r = 0; r < 4; ++r) {
      for (let k = 0; k < 4; ++k) out[c*4+r]! += a[k*4+r]! * b[c*4+k]!;
    }
  }
  return out;
}

function normalize(v: Vec3): Vec3 {
  const n = Math.hypot(...v) || 1;
  return [v[0]/n, v[1]/n, v[2]/n];
}

function cross(a: Vec3, b: Vec3): Vec3 {
  return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]];
}

function dot(a: Vec3, b: Vec3): number {
  return a[0]*b[0]+a[1]*b[1]+a[2]*b[2];
}

function lookAt(eye: Vec3): Matrix {
  const z = normalize(eye);
  const x = normalize(cross([0, 1, 0], z));
  const y = cross(z, x);
  return new Float32Array([
    x[0], y[0], z[0], 0, x[1], y[1], z[1], 0,
    x[2], y[2], z[2], 0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1,
  ]);
}

function perspective(aspect: number): Matrix {
  const f = 1/Math.tan(Math.PI/7), near = .1, far = 80;
  return new Float32Array([
    f/aspect, 0, 0, 0, 0, f, 0, 0,
    0, 0, (far+near)/(near-far), -1, 0, 0, 2*far*near/(near-far), 0,
  ]);
}

const vertexSource = `#version 300 es
in vec3 position;
uniform mat4 transform;
void main() { gl_Position = transform * vec4(position, 1.0); }`;
const fragmentSource = `#version 300 es
precision mediump float;
out vec4 color;
void main() { color = vec4(0.48, 0.20, 0.24, 0.8); }`;

function shader(gl: WebGL2RenderingContext, type: number, source: string): WebGLShader {
  const result = gl.createShader(type);
  if (!result) throw new Error('Unable to create shader');
  gl.shaderSource(result, source);
  gl.compileShader(result);
  if (!gl.getShaderParameter(result, gl.COMPILE_STATUS)) {
    const error = gl.getShaderInfoLog(result);
    gl.deleteShader(result);
    throw new Error(error || 'Shader compilation failed');
  }
  return result;
}

function gridGeometry(): Float32Array {
  const out: number[] = [];
  for (let i = -15; i <= 15; ++i) {
    out.push(i, -1.3, -12, i, -1.3, 8);
    out.push(-15, -1.3, i, 15, -1.3, i);
  }
  return new Float32Array(out);
}

export class SpatialScene {
  private gl: WebGL2RenderingContext;
  private program: WebGLProgram;
  private buffer: WebGLBuffer;
  private vao: WebGLVertexArrayObject;
  private transform: WebGLUniformLocation;
  private observer: ResizeObserver;
  private yaw = 0;
  private pitch = .12;
  private distance = 7.8;
  private panX = 0;
  private panY = 0;

  constructor(private canvas: HTMLCanvasElement, private lost: () => void) {
    const gl = canvas.getContext('webgl2', {alpha:true, antialias:true, failIfMajorPerformanceCaveat:true});
    if (!gl) throw new Error('WebGL 2 unavailable');
    this.gl = gl;
    const vs = shader(gl, gl.VERTEX_SHADER, vertexSource);
    const fs = shader(gl, gl.FRAGMENT_SHADER, fragmentSource);
    const program = gl.createProgram();
    if (!program) throw new Error('Unable to create program');
    gl.attachShader(program, vs);
    gl.attachShader(program, fs);
    gl.linkProgram(program);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      throw new Error(gl.getProgramInfoLog(program) || 'Program linking failed');
    }
    const buffer = gl.createBuffer(), vao = gl.createVertexArray();
    const transform = gl.getUniformLocation(program, 'transform');
    if (!buffer || !vao || !transform) throw new Error('Unable to create scene resources');
    this.program = program;
    this.buffer = buffer;
    this.vao = vao;
    this.transform = transform;
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.bufferData(gl.ARRAY_BUFFER, gridGeometry(), gl.STATIC_DRAW);
    const position = gl.getAttribLocation(program, 'position');
    gl.enableVertexAttribArray(position);
    gl.vertexAttribPointer(position, 3, gl.FLOAT, false, 0, 0);
    this.observer = new ResizeObserver(() => this.draw());
    this.observer.observe(canvas);
    canvas.addEventListener('webglcontextlost', this.contextLost);
    this.draw();
  }

  reset() {
    this.yaw = 0;
    this.pitch = .12;
    this.distance = 7.8;
    this.panX = 0;
    this.panY = 0;
    this.draw();
  }

  pan(dx: number, dy: number) {
    const rect = this.canvas.getBoundingClientRect();
    this.panX = Math.max(-rect.width*.2, Math.min(rect.width*.2, this.panX+dx));
    this.panY = Math.max(-rect.height*.2, Math.min(rect.height*.2, this.panY+dy));
    this.draw();
  }

  orbit(dx: number, dy: number) {
    this.yaw = Math.max(-.9, Math.min(.9, this.yaw+dx));
    this.pitch = Math.max(-.65, Math.min(.75, this.pitch+dy));
    this.draw();
  }

  zoom(delta: number) {
    this.distance = Math.max(5.8, Math.min(16, this.distance+delta));
    this.draw();
  }

  private draw() {
    const gl = this.gl, rect = this.canvas.getBoundingClientRect();
    const style = this.canvas.parentElement?.style;
    style?.setProperty('--orbit-x', (this.pitch-.12)*180/Math.PI+'deg');
    style?.setProperty('--orbit-y', this.yaw*180/Math.PI+'deg');
    style?.setProperty('--orbit-scale', String(7.8/this.distance));
    style?.setProperty('--pan-x', this.panX+'px');
    style?.setProperty('--pan-y', this.panY+'px');
    if (!rect.width || !rect.height || gl.isContextLost()) return;
    const scale = Math.min(devicePixelRatio || 1, 2);
    const width = Math.round(rect.width*scale), height = Math.round(rect.height*scale);
    if (this.canvas.width !== width || this.canvas.height !== height) {
      this.canvas.width = width;
      this.canvas.height = height;
    }
    const d = this.distance, cp = Math.cos(this.pitch);
    const eye: Vec3 = [d*Math.sin(this.yaw)*cp, d*Math.sin(this.pitch), d*Math.cos(this.yaw)*cp];
    const units = 2*d*Math.tan(Math.PI/7)/rect.height;
    const pan = new Float32Array([
      1, 0, 0, 0,
      0, 1, 0, 0,
      0, 0, 1, 0,
      this.panX*units, -this.panY*units, 0, 1,
    ]);
    const transform = multiply(perspective(width/height), multiply(pan, lookAt(eye)));
    gl.viewport(0, 0, width, height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.useProgram(this.program);
    gl.bindVertexArray(this.vao);
    gl.uniformMatrix4fv(this.transform, false, transform);
    gl.drawArrays(gl.LINES, 0, 124);
  }

  private contextLost = (e: Event) => { e.preventDefault(); this.lost(); };

  destroy() {
    this.observer.disconnect();
    this.canvas.removeEventListener('webglcontextlost', this.contextLost);
    this.gl.deleteBuffer(this.buffer);
    this.gl.deleteVertexArray(this.vao);
    this.gl.deleteProgram(this.program);
  }
}
