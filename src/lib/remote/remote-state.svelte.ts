import type { TrunkError } from "../invoke.js";
import type { AutofetchReport } from "./autofetch-status.js";

export type RemoteOpKind = "push" | "pull" | "fetch";

export interface RemoteState {
	isRunning: boolean;
	error: TrunkError | null;
	/** The operation whose failure `error` reports, which a later one leaves alone. */
	failedOp: RemoteOpKind | null;
	lastOp: RemoteOpKind | null;
	/** The repository's name once the tab that showed this state has closed. */
	closedTabName: string | null;
	fetchCompleted(): void;
	autofetch?: AutofetchReport;
}

export function createRemoteState(
	fetchCompleted: () => void = () => {},
): RemoteState {
	const state: RemoteState = $state({
		isRunning: false,
		error: null as TrunkError | null,
		failedOp: null as RemoteOpKind | null,
		lastOp: null as RemoteOpKind | null,
		closedTabName: null as string | null,
		fetchCompleted,
	});
	return state;
}
