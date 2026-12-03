import type { Failure } from "../api";
import { errorText } from "../i18n";

export type SourcedFailure = Failure & { source: string };

/** Feilmelding med det feilaktige stedet i teksten markert. */
export default function InputError(props: { error: SourcedFailure; id?: string }) {
  return (
    <div class="error" role="alert" id={props.id}>
      <p>{errorText(props.error)}</p>
      <code>
        {props.error.source.slice(0, props.error.start)}
        <mark>{props.error.source.slice(props.error.start, props.error.end) || " "}</mark>
        {props.error.source.slice(props.error.end)}
      </code>
    </div>
  );
}
