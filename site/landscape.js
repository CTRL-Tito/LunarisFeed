// A fixed seed keeps the same mountain silhouettes in both themes.
const canvas = document.querySelector("canvas");
const ctx = canvas.getContext("2d");
function paint() {
  const width = canvas.clientWidth;
  const height = canvas.clientHeight;
  if (!width || !height) return;
  const scale = Math.min(devicePixelRatio, 2);
  canvas.width = width * scale;
  canvas.height = height * scale;
  ctx.scale(scale, scale);
  let seed = 376;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const night = document.documentElement.dataset.theme === "dark";
  const colors = night
    ? ["#302a46", "#3e3557", "#514368", "#384663", "#284258", "#222839"]
    : ["#efe3d7", "#ead1bf", "#dcb39b", "#c68e78", "#a46e5e", "#704e48"];
  const small = width < 761;
  const xSun = width * (small ? 0.13 : 0.135);
  const ySun = height * 0.33;
  const radius = Math.min(width * 0.052, height * 0.083);
  ctx.fillStyle = night ? "#ebbcba" : "#db8869";
  ctx.beginPath();
  ctx.arc(xSun, ySun, radius, 0, Math.PI * 2);
  ctx.fill();
  if (night) {
    ctx.globalCompositeOperation = "destination-out";
    ctx.beginPath();
    ctx.arc(
      xSun + radius * 0.45,
      ySun - radius * 0.32,
      radius * 0.92,
      0,
      Math.PI * 2,
    );
    ctx.fill();
    ctx.globalCompositeOperation = "source-over";
  }
  // Small flocks above the passes.
  ctx.strokeStyle = night ? "#c4a7e7" : "#825847";
  for (const [x, y, size] of [
    [0.8, 0.27, 8],
    [0.835, 0.22, 10],
    [0.86, 0.266, 6],
    [0.873, 0.2, 5],
    [0.2, 0.32, 6],
    [0.22, 0.27, 5],
  ]) {
    const s = small ? size * 0.55 : size;
    ctx.save();
    ctx.translate(width * x, height * y);
    ctx.rotate(random() * 0.6 - 0.3);
    ctx.lineWidth = s * 0.17;
    ctx.beginPath();
    ctx.moveTo(-s, -s * 0.34);
    ctx.quadraticCurveTo(-s * 0.3, -s * 0.33, 0, s * 0.16);
    ctx.quadraticCurveTo(s * 0.4, -s * 0.45, s, -s * 0.4);
    ctx.stroke();
    ctx.restore();
  }
  colors.forEach((color, i) => {
    const ridge = new Float32Array(width + 1);
    for (let x = 0; x <= width; x++) {
      const t = x / width;
      ridge[x] =
        height *
        (0.315 +
          i * 0.078 +
          Math.min(t, 1 - t) * (0.82 - i * 0.085) +
          0.042 * Math.sin(22 * t + i * 4) +
          0.017 * Math.cos(55 * t + i * 6.8));
    }
    for (let step = 64; step >= 1; step /= 2) {
      let a = random(),
        b = random();
      for (let x = 0; x <= width; x++) {
        if (x % step === 0) {
          a = b;
          b = random();
        }
        ridge[x] +=
          ((((b - a) * (x % step)) / step + a - 0.5) *
            Math.pow(step, 0.72) *
            height) /
          520;
      }
    }
    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.moveTo(0, height);
    ridge.forEach((y, x) => ctx.lineTo(x, y));
    ctx.lineTo(width, height);
    ctx.fill();
    if (i < 3) return;
    for (let x = 0; x < width; x += 1 + random() * 3) {
      const y = ridge[Math.floor(x)];
      const h = ((i - 2) ** 2 * (0.5 + random() ** 3 * 5) * height) / 500;
      ctx.beginPath();
      ctx.moveTo(x, y - h);
      for (let j = 1; j <= 7; j++) {
        ctx.lineTo(x - h * j * 0.024, y - h + j * h * 0.15);
        ctx.lineTo(x - h * j * 0.012, y - h + j * h * 0.14);
      }
      for (let j = 7; j >= 1; j--) {
        ctx.lineTo(x + h * j * 0.024, y - h + j * h * 0.15);
        ctx.lineTo(x + h * j * 0.012, y - h + j * h * 0.14);
      }
      ctx.fill();
    }
  });
  // Paper grain and a soft transition back to the page.
  const pixels = ctx.getImageData(0, 0, canvas.width, canvas.height);
  const data = pixels.data;
  for (let i = 0; i < data.length; i += 4) {
    const noise = (random() - 0.5) * 19;
    data[i] += noise;
    data[i + 1] += noise;
    data[i + 2] += noise;
  }
  ctx.putImageData(pixels, 0, 0);
  const fade = ctx.createLinearGradient(0, height * 0.59, 0, height);
  fade.addColorStop(0, "transparent");
  fade.addColorStop(1, "black");
  ctx.globalCompositeOperation = "destination-out";
  ctx.fillStyle = fade;
  ctx.fillRect(0, 0, width, height);
  ctx.globalCompositeOperation = "source-over";
}
new ResizeObserver(paint).observe(canvas);
new MutationObserver(paint).observe(document.documentElement, {
  attributeFilter: ["data-theme"],
});
