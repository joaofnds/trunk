import { isTrunkError, type TrunkError } from "../invoke.js";

const NO_CONNECTION = new Set<TrunkError["code"]>([
	"machine_not_connected",
	"connection_ended",
]);

/** The tab of the repository says so by itself, so a refresh no one asked
 *  for says nothing of such a rejection. */
export function failedForNoConnection(rejection: unknown): boolean {
	return isTrunkError(rejection) && NO_CONNECTION.has(rejection.code);
}
