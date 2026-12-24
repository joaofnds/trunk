let frozen = false;

/** Whether work is held back while an update installs. */
export function isUpdateFrozen(): boolean {
	return frozen;
}

export function setUpdateFrozen(value: boolean): void {
	frozen = value;
}
