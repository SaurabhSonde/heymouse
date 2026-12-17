import { hydrateRoot } from "react-dom/client";
import { Page } from "./Page";
import "./styles.css";

// The markup is already in the page (scripts/prerender.mjs); this attaches
// the interactions to it.
hydrateRoot(document.getElementById("root")!, <Page />);
