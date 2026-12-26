import type {
	CommandError,
	CopyAfterPull,
	ErrorCode,
} from "./command-replies.js";

type WindowErrorCode = "delete_refused" | "unknown_error" | "update_preparing";

interface TrunkErrorProps extends Omit<CommandError, "code"> {
	readonly code: ErrorCode | WindowErrorCode;
}

/** Every failure a command ends in, and the few the window gives in its place. */
export class TrunkError extends Error {
	override readonly name = "TrunkError";
	readonly code: TrunkErrorProps["code"];
	readonly pullSafetyCopy: CopyAfterPull | null;
	readonly workingRevision: string | null;

	constructor(props: TrunkErrorProps, options?: ErrorOptions) {
		super(props.message, options);
		this.code = props.code;
		this.pullSafetyCopy = props.pull_safety_copy ?? null;
		this.workingRevision = props.working_revision ?? null;
	}
}
