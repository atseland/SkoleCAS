/** Et fargenavn fra motoren som CSS-verdi: en variabel (`--obj-1`) eller en egen farge. */
export const cssColor = (color: string) => (color.startsWith("--") ? `var(${color})` : color);
