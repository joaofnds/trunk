import { render, screen } from "@testing-library/svelte";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import Age from "../../components/Age.svelte";
import { clockContext } from "./clock-context.js";

const TWO_HOURS = 2 * 60 * 60;

export function showTwoHoursOld(options: { readonly omitsAgo?: boolean } = {}) {
	const scheduler = new FakeScheduler();
	const at = Math.floor(scheduler.wallTimeMs() / 1000) - TWO_HOURS;
	render(Age, { props: { at, ...options }, context: clockContext(scheduler) });

	return { at, age: screen.getByText(/^2h/) };
}
