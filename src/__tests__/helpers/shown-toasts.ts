import { render } from "@testing-library/svelte";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import Toast from "../../components/Toast.svelte";
import { toasts } from "../../lib/toast.svelte.js";
import { clockContext } from "./clock-context.js";

export function toastsShown(): { message: string; kind: string }[] {
	return toasts.items.map(({ message, kind }) => ({ message, kind }));
}

export function messagesShown(): string[] {
	return toasts.items.map(({ message }) => message);
}

export function errorsShown(): string[] {
	return toasts.items
		.filter(({ kind }) => kind === "error")
		.map(({ message }) => message);
}

export function successesShown(): string[] {
	return toasts.items
		.filter(({ kind }) => kind === "success")
		.map(({ message }) => message);
}

export function showToasts(): FakeScheduler {
	const scheduler = new FakeScheduler();
	render(Toast, {
		props: { shownRepositoryPath: null },
		context: clockContext(scheduler),
	});

	return scheduler;
}
