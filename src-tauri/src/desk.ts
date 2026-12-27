// What omp has only in its terminal, for the sessions omp desk opens. The work is done by omp's own code; this file
// switches it on and off and tells the app how it goes, as one JSON status under the key "desk".
const VIBE = "vibe-mode"
const CODE = "@oh-my-pi/pi-coding-agent/"

/** What a panel of omp's says now: its lines, what still runs, how far it is, and how it ended. */
function read(view: any) {
	const at = { lines: [] as string[], busy: [] as string[], part: undefined as number | undefined, end: view.props().tone as string | undefined }
	const walk = (n: any) => {
		const p = n.props()
		if (p.role === "omp.sheet.head" || p.role === "omp.overlay.hints") return // its title and its keys
		if (n.kind === "spinner" && p.label) at.busy.push(p.label)
		if (n.kind === "meter") at.part = p.value
		const text = p.spans?.map((s: any) => s.t).join("") ?? p.text
		if (text?.trim()) at.lines.push(text.trim())
		n.children().forEach(walk)
	}
	view.children().forEach(walk)
	return { ...at, lines: at.lines.slice(-12) }
}

export default function (pi: any) {
	// Handed over to omp's own terminal: the command waits in its box, for the user to send.
	const type = process.env.OMP_DESK_TYPE
	if (type !== undefined) return void pi.on("session_start", (_: any, ctx: any) => void (type && ctx.ui.setEditorText(type)))

	const omp = pi.pi
	const main = () => omp.AgentRegistry.global().get(omp.MAIN_AGENT_ID)?.session
	let ui: any
	const state: Record<string, any> = {}
	let said = ""
	const tell = (part: object) => {
		const text = JSON.stringify(Object.assign(state, part))
		if (text !== said) ui?.setStatus("desk", (said = text) === "{}" ? undefined : text)
	}
	/** The tools from before vibe mode; set while it is on. */
	let before: string[] | undefined

	/** The mode that has to be left first, if any. */
	const busyWith = (s: any, own: string) => {
		const goal = s.getGoalModeState()
		const on = [s.getPlanModeState()?.enabled && "plan", before && "vibe", s.getPreciseModeState()?.enabled && "precise", (goal?.enabled || goal?.goal?.status === "paused") && "goal"]
		return on.find(m => m && m !== own)
	}

	// ---- vibe ----
	async function enter(s: any, ctx: any) {
		const tools = s.getEnabledToolNames()
		await s.activateVibeTools(["read", ...(s.hasBuiltInTool("todo") ? ["todo"] : [])])
		s.setVibeModeState({ enabled: true })
		before = tools
		if (s.isStreaming) await s.sendVibeModeContext({ deliverAs: "steer" })
		ctx.ui.setStatus(VIBE, "on")
	}
	async function leave(s: any, ctx: any) {
		// As in the terminal: a waiting message must not start on tools that are about to go.
		await s.withQueueDrainPaused(async () => {
			if (s.isStreaming) await s.abort()
			const call = (name: string, params: object) => s.getToolByName(name).execute("desk", params)
			const { screens = [] } = (await call("vibe_list", {})).details
			for (const w of screens) if (w.state !== "dead") await call("vibe_kill", { session: w.id })
			await s.deactivateVibeTools(before ?? [])
			s.setVibeModeState(undefined)
		})
		before = undefined
		s.sessionManager.appendModeChange("none")
		ctx.ui.setStatus(VIBE, undefined)
	}
	const command = (name: string, description: string, run: (args: string, ctx: any, s: any) => unknown) =>
		pi.registerCommand(name, { description, handler: async (args: string, ctx: any) => void (await run(args.trim(), ctx, main())) })

	command("vibe", "Direct workers instead of doing the work itself", async (args, ctx, s) => {
		if (before) return leave(s, ctx)
		const other = busyWith(s, "vibe")
		if (other) return ctx.ui.notify(`Leave ${other} mode first.`, "warning")
		const previousTools = s.getEnabledToolNames()
		await enter(s, ctx)
		s.sessionManager.appendModeChange("vibe", { previousTools })
		if (args) pi.sendUserMessage(args)
	})

	// ---- precise ----
	const precise = (s: any, on: boolean) => (s.setPreciseModeState(on ? { enabled: true } : undefined), tell({ precise: on || undefined }))
	command("precise", "Goes on by itself when a check finds cut corners", (args, ctx, s) => {
		const on = !state.precise
		const other = on && busyWith(s, "precise")
		if (other) return ctx.ui.notify(`Leave ${other} mode first.`, "warning")
		precise(s, on)
		s.sessionManager.appendModeChange(on ? "precise" : "none")
		if (args) pi.sendUserMessage(args)
	})

	// ---- names ----
	// The terminal has the title model name a session after its first message; omp keeps that from anything that drives it.
	let naming = false
	pi.on("message_end", async (e: any) => {
		const s = main()
		if (e.message.role !== "user" || naming || !s || s.sessionName) return
		const id = s.sessionManager.getSessionId()
		const said = [...s.sessionManager.getBranch().flatMap((x: any) => (x.type === "message" && x.message.role === "user" ? [x.message] : [])), e.message]
		const words = (c: any) => (typeof c === "string" ? c : c.filter((p: any) => p.type === "text").map((p: any) => p.text).join("\n"))
		naming = true
		// Not waited for: the answer goes on meanwhile. omp gives nothing for a mere greeting, so the next message tries again.
		s.generateTitle(said.map((m: any) => words(m.content)).join("\n\n").slice(0, 4000))
			.then(async (title: string | null) => {
				if (!title || s.sessionName || s.sessionManager.getSessionId() !== id) return
				await s.sessionManager.setSessionName(title, "auto")
				tell({ named: title })
			})
			.catch(() => {}) // It keeps its first words as a name.
			.finally(() => (naming = false))
	})

	// ---- models for other jobs ----
	// omp's own `set_model` moves the session to that model whatever the role, and does not save it.
	command("desk-role", "Which model does a job, now and in new sessions", (args, _, s) => {
		const [role, selector] = args.split(" ")
		s.settings.setModelRole(role, selector)
	})

	// ---- going on ----
	// omp's own `--restore`, which it only takes in the terminal: the turn that was cut off, and the agents that were at work.
	command("desk-restore", "Goes on where omp was cut off", async (_, ctx, s) => {
		const { restoreSession } = await import(`${CODE}task/restore`)
		const { eventBus, subagentEventBus } = s.getToolByName("task")?.session ?? {}
		// Not waited for: this may be hours of work, and a command has to end.
		restoreSession(s, { eventBus, subagentEventBus }).catch((e: any) => ctx.ui.notify(String(e.message ?? e), "error"))
	})

	// ---- pause ----
	command("pause", "Holds every agent at its next step, until you resume", async () => {
		const { agentPauseGate: gate } = await import("@oh-my-pi/pi-agent-core")
		if (gate.paused) gate.resume()
		else gate.pause()
		tell({ paused: gate.paused ? Date.now() : undefined })
	})

	// ---- schedule ----
	const listed = (s: any) => tell({ schedule: s.scheduledPrompts.prompts.length ? s.scheduledPrompts.prompts.map((p: any) => ({ id: p.id, text: p.text, dueAt: p.dueAt })) : undefined })
	command("schedule", "Sends a prompt later: 2h30m, 14:05 or reset, then the prompt", async (args, ctx, s) => {
		const { parseScheduleCommand, resolveScheduleWhen, formatScheduledConfirmation, formatScheduledList } = await import(`${CODE}session/scheduled-prompts`)
		const plans = s.scheduledPrompts
		const c = parseScheduleCommand(args)
		if (c.kind === "list") return ctx.ui.notify(formatScheduledList(plans.prompts, Date.now()), "info")
		if (c.kind === "cancel") return c.target === "all" ? plans.cancelAll() : plans.cancel(Number(c.target.replace("#", "")))
		if (!c.text) return ctx.ui.notify("Write the prompt after the time.", "warning")
		const when = await resolveScheduleWhen(c.when, Date.now(), () => s.resolveRateLimitResetAt(AbortSignal.timeout(10_000)))
		if (when.message) return ctx.ui.notify(when.message, "warning")
		ctx.ui.notify(formatScheduledConfirmation(plans.add(c.text, when.dueAt), Date.now()), "info")
	})

	// ---- side agents, rules, cleaning up: omp's own controllers, with the app as their screen ----
	const screen = (ctx: any, s: any, show: (view: any) => void) => {
		const tools = s.getToolByName("task")?.session ?? {}
		return {
			session: s, sessionManager: s.sessionManager, settings: s.settings, mcpManager: tools.mcpManager, eventBus: tools.eventBus, subagentEventBus: tools.subagentEventBus,
			showStatus: (t: string) => ctx.ui.notify(t, "info"), showWarning: (t: string) => ctx.ui.notify(t, "warning"), showError: (t: string) => ctx.ui.notify(t, "error"),
			showHookSelector: (title: string, options: any[]) => ctx.ui.select(title, options), showHookConfirm: (title: string, text: string) => ctx.ui.confirm(title, text), showHookInput: (title: string, hint?: string) => ctx.ui.input(title, hint),
			dispatchTangent: () => ({ start() {}, [Symbol.dispose]() {} }),
			shell: { dock: { slot: () => ({ set: (draw: () => any) => show(draw()) }) }, dismissDock: () => {} },
		}
	}
	/** Tells how a run goes, from the panel omp made for it, until it is over. */
	const follow = (key: string, about: string, view: any, going: () => boolean, over: () => boolean) => {
		const look = () => {
			const at = going() ? { about, ...read(view) } : undefined
			if (at && over()) at.end ??= at.lines.at(-1)?.startsWith("Clean:") ? "success" : "warning"
			tell({ [key]: at })
			if (at && !at.end) setTimeout(look, 400)
		}
		setTimeout(look) // omp fills the panel just before it counts the run as started
	}
	command("tan", "Sends an agent off on side work, with this conversation in mind", async (args, ctx, s) => {
		const { TanCommandController } = await import(`${CODE}modes/controllers/tan-command-controller`)
		await new TanCommandController(screen(ctx, s, () => {})).start(args)
	})
	/** Runs one of omp's controllers that fill a panel. "stop" ends the run, or puts away one that is over. */
	const panel = (key: string, file: string, name: string, going: (c: any) => boolean) => {
		let last: any
		return async (args: string, ctx: any, s: any) => {
			if (last && going(last)) last.handleEscape()
			if (args === "stop") return last && going(last) ? undefined : tell({ [key]: undefined })
			if (last && going(last)) return ctx.ui.notify("The last run is still stopping.", "warning")
			const Controller = (await import(`${CODE}modes/controllers/${file}`))[name]
			let over = false
			const mine = (last = new Controller(screen(ctx, s, view => follow(key, args, view, () => last === mine && going(mine), () => over))))
			// /omfg goes on after this; /cleanse is over then, and omp 19.8 forgets to say so in its panel.
			mine.start(args).then(() => (over = key === "clean"), (e: any) => ctx.ui.notify(String(e.message ?? e), "error"))
		}
	}
	command("omfg", "Turns a complaint into a rule that stops it from happening again", panel("rule", "omfg-controller", "OmfgController", c => c.hasActiveRequest()))
	command("cleanse", "Finds errors in the project and sends agents to fix them", panel("clean", "cleanse-command-controller", "CleanseCommandController", c => c.hasActiveRun()))

	command("plan-review", "Opens the latest plan again, to approve or refine it", async (_, ctx, s) => {
		const propose = s.getPlanModeState()?.enabled && s.peekPlanProposalHandler()
		if (!propose) return ctx.ui.notify("Turn plan mode on first.", "warning")
		// omp answers with what the model has to be told, as after its own proposal.
		const told = await propose("").catch((e: any) => ctx.ui.notify(String(e.message ?? e), "warning"))
		if (told && !s.getPlanModeState()?.enabled) pi.sendMessage({ customType: "desk-plan", content: told.content[0].text, display: false }, { triggerTurn: true })
	})

	pi.on("session_start", async (_: any, ctx: any) => {
		const s = main()
		if (ctx.agent.kind !== "main" || !s) return
		ui = ctx.ui
		// In the terminal its screen starts the clock for scheduled prompts.
		s.scheduledPrompts.subscribe(() => listed(s))
		s.scheduledPrompts.start()
		listed(s)
		const last = ctx.sessionManager.getBranch().findLast((e: any) => e.type === "mode_change")
		if (last?.mode === "precise") precise(s, true)
		if (last?.mode !== "vibe") return
		await enter(s, ctx)
		before = last.data?.previousTools ?? before
	})
}
