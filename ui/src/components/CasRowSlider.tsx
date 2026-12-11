// Glideren under en CAS-rad som definerer en glider (`a := 2` vist i grafikken). Samme kontroll som
// i Utforsk (`SliderControl`): dra, spill av og endre grensene. Motoren regner ut alt; radene som
// bruker glideren, hentes på nytt med øyeblikksbildet.
import { Show } from "solid-js";
import SliderControl from "./SliderControl";
import { rowObject } from "./CasRowObject";
import { type CasRowSlotProps } from "./CasRowExtras";

export default function CasRowSlider(props: CasRowSlotProps) {
  const object = () => rowObject(props.slot());
  return (
    <Show when={object()}>
      {(o) => <Show when={o().slider}>{(s) => <SliderControl object={o()} slider={s()} />}</Show>}
    </Show>
  );
}
