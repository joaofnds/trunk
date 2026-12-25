import { mount } from "svelte";
import "../../../src/app.css";
import Catalog from "../../../src/lib/ui/Catalog.svelte";
import "./bindings.js";
import { browserRings, FocusWalk } from "./focus-walk.js";

window.__trunkFocus = {
	browserRings,
	watch: (root) => FocusWalk.start(root),
};

mount(Catalog, { target: document.getElementById("app") as HTMLElement });
