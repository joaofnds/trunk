import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { SCHEDULER, type Scheduler } from "./lib/scheduler.js";

export function mountApp(scheduler: Scheduler): void {
	const target = document.getElementById("app");
	if (!target) throw new Error("Missing #app element");

	mount(App, { target, context: new Map([[SCHEDULER, scheduler]]) });
}
