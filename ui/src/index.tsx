import { reportStartup } from "./crash";
import { render } from "solid-js/web";
import "katex/dist/katex.min.css";
import "./styles.css";
import App from "./App";

try {
  render(() => <App />, document.getElementById("root")!);
} catch (e) {
  reportStartup(e);
}
