import type { ErrorCode } from "../command-replies.js";
import type { FieldRefusal } from "../form-request.js";
import { TrunkError } from "../trunk-error.js";

const REFUSES_THE_NAME: ReadonlySet<TrunkError["code"]> = new Set<ErrorCode>([
	"branch_exists",
	"invalid_branch_name",
	"invalid_ref",
	"tag_exists",
]);

/** What a form that asked for a name says under it, or null where the failure is
 *  about something else. */
export function refusedName(error: unknown): FieldRefusal | null {
	return error instanceof TrunkError && REFUSES_THE_NAME.has(error.code)
		? { field: "name", reason: error.message }
		: null;
}
