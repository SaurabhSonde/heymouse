import { renderToString } from "react-dom/server";
import { Page } from "./Page";

/** The page's markup for its first state, written into dist/index.html at build time. */
export function render(): string {
  return renderToString(<Page />);
}
