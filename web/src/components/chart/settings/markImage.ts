/**
 * Image that a unit chart repeats: an address of the web, or a file of the reader, which is kept
 * whole in the settings of the chart, as a `data:` address.
 */

/**
 * Longest address kept, as the server does (`chart_settings.rs`).
 */
const LONGEST = 100_000

/**
 * Side of a file too large to be kept as it is, once redrawn. A mark is a few characters high.
 */
const SIDE = 128

/**
 * Can a text be the address of an image, or still nothing?
 *
 * @param text Text typed or saved.
 */
export function isImageAddress(text: string): boolean {
  return text === '' || (text.length <= LONGEST && /^(?:https?:\/\/|data:image\/)/i.test(text))
}

/**
 * Is an address that of a file kept in the settings?
 *
 * @param address Address.
 */
export function isFile(address: string): boolean {
  return address.startsWith('data:')
}

/**
 * Address of a file, redrawn smaller when it is too long to be kept.
 *
 * @param file Image chosen.
 * @throws Error When the file is no image that the browser can draw.
 */
export async function addressOfFile(file: File): Promise<string> {
  const address = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(reader.result as string)
    reader.onerror = () => reject(reader.error)
    reader.readAsDataURL(file)
  })
  const image = new Image()
  image.src = address
  await image.decode()
  if (isImageAddress(address)) {
    return address
  }
  // An SVG may have no size of its own.
  const [wide, high] = [image.naturalWidth || SIDE, image.naturalHeight || SIDE]
  const scale = SIDE / Math.max(wide, high)
  const canvas = document.createElement('canvas')
  canvas.width = Math.max(1, Math.round(wide * scale))
  canvas.height = Math.max(1, Math.round(high * scale))
  canvas.getContext('2d')!.drawImage(image, 0, 0, canvas.width, canvas.height)
  return canvas.toDataURL('image/png')
}
