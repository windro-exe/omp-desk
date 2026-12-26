// Lays out the land away from the page, which would stand still for a second otherwise.
import { survey, type Peak } from './atlas'

onmessage = (e: MessageEvent<[peaks: Peak[], tall: boolean]>) => {
	const l = survey(...e.data)
	l.bake()
	postMessage(l.made())
}
