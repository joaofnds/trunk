import { flattenedKeepingLineBreaks } from "./display-text.js";

export type ToastKind = "success" | "error";

interface About {
	/** The path of the repository it is about, where that is known. */
	readonly repository: string | null;
}

export interface Toast extends About {
	readonly id: number;
	readonly message: string;
	readonly kind: ToastKind;
}

const NOTHING_KNOWN: About = { repository: null };

let _toasts = $state<Toast[]>([]);
let _nextId = 0;

export const toasts = {
	get items(): readonly Toast[] {
		return _toasts;
	},
};

/** More errors than this would stack past the top of the window, out of reach. */
const MAX_ERRORS = 3;

/** A success clears the errors on screen, since the user has moved on and an
 *  old reason would read as current, and `Toast.svelte` takes it down after a
 *  while. An error says why something the user asked for did not happen, so it
 *  stays until clicked. An error already on screen is not shown twice, and past
 *  `MAX_ERRORS` the oldest goes. */
export function showToast(
	message: string,
	kind: ToastKind,
	{ repository }: About = NOTHING_KNOWN,
): void {
	const toast = {
		id: _nextId++,
		message: flattenedKeepingLineBreaks(message),
		kind,
		repository,
	};
	if (kind === "success") {
		clearErrorToasts();
		_toasts = [..._toasts, toast];
	} else {
		showError(toast);
	}
}

export function clearErrorToasts(): void {
	_toasts = _toasts.filter((t) => t.kind !== "error");
}

export function clearErrorsSaying(reason: string): void {
	_toasts = _toasts.filter(
		(t) => t.kind !== "error" || !t.message.includes(reason),
	);
}

function showError(toast: Toast): void {
	const errors = _toasts.filter((t) => t.kind === "error");
	const repeats = errors.some(
		({ message, repository }) =>
			message === toast.message && repository === toast.repository,
	);
	if (repeats) return;

	const dropped = new Set(errors.slice(0, errors.length - MAX_ERRORS + 1));
	_toasts = [..._toasts.filter((t) => !dropped.has(t)), toast];
}

export function dismissToast(id: number): void {
	_toasts = _toasts.filter((t) => t.id !== id);
}
