// ARIA-tilstander som `aria-pressed` og `aria-expanded` må være strengene "true" og "false". Solid 2
// gjør `true` til et tomt attributt og fjerner det ved `false`; det leser skjermlesere som ingen
// tilstand. `undefined` fjerner attributtet, som før.
export const ariaBool = (value: boolean | undefined): "true" | "false" | undefined =>
  value === undefined ? undefined : value ? "true" : "false";
