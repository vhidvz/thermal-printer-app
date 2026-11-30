// A Persian receipt drawn by the browser, exactly as a web page's receipt is: the browser shapes
// and joins the letters, and the bridge only prints the pixels. Printing it proves the whole path.

export async function renderSample(widthDots: number): Promise<string> {
  await document.fonts.load('400 24px "Vazirmatn Variable"')
  const scale = widthDots / 576
  const lines: Array<[string, number, 'right' | 'center' | 'left', number]> = [
    ['فروشگاه نمونه', 34, 'center', 800],
    [new Intl.DateTimeFormat('fa-IR-u-ca-persian', { dateStyle: 'full', timeStyle: 'short', timeZone: 'Asia/Tehran' }).format(new Date()), 20, 'center', 400],
    ['—'.repeat(18), 20, 'center', 400],
    ['فیلتر روغن × ۱                 ۲۴۰٬۰۰۰', 22, 'right', 500],
    ['لنت ترمز جلو × ۲              ۱٬۹۶۰٬۰۰۰', 22, 'right', 500],
    ['—'.repeat(18), 20, 'center', 400],
    ['جمع: ۲٬۲۰۰٬۰۰۰ ریال', 30, 'right', 800],
    ['Thermal Printer · test ۱۲۳ 123', 18, 'center', 400],
  ]
  const lineHeight = (size: number) => Math.round(size * 1.7 * scale)
  const height = lines.reduce((h, [, size]) => h + lineHeight(size), 24)

  const canvas = document.createElement('canvas')
  canvas.width = widthDots
  canvas.height = height
  const ctx = canvas.getContext('2d')!
  ctx.fillStyle = '#fff'
  ctx.fillRect(0, 0, widthDots, height)
  ctx.fillStyle = '#000'
  ctx.direction = 'rtl'
  let y = 12
  for (const [text, size, align, weight] of lines) {
    ctx.font = `${weight} ${Math.round(size * scale)}px "Vazirmatn Variable"`
    ctx.textAlign = align
    y += lineHeight(size)
    const x = align === 'center' ? widthDots / 2 : align === 'right' ? widthDots - 12 : 12
    ctx.fillText(text, x, y - Math.round(size * 0.45 * scale))
  }
  return canvas.toDataURL('image/png')
}
