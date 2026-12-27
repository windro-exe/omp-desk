// omp desk's main agents: /agent <name>, /agent off, or /agent alone to choose one.
// Each is a Markdown file in ~/.omp/agent/main-agents. Its text takes the place of omp's own role, style and personality;
// what omp says about its tools, skills and way of working stays. Lines of the header, all optional:
// description, model, effort, tools, skills and deny (commands, * stands for anything).
// omp desk writes this file; changes to it are lost.
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"

const KEY = "main-agents"
type Agent = { name: string; model?: string; effort?: string; tools?: string[]; skills?: string[]; deny: string[]; description: string; text: string }

function read(file: string, name: string): Agent {
	const [, head = "", text] = readFileSync(file, "utf8").replace(/\r/g, "").match(/^\uFEFF?(?:---\n([\s\S]*?)\n?---(?:\n|$))?([\s\S]*)$/)!
	const at = (key: string) => head.match(new RegExp(`^${key}:[ \\t]*(.*)$`, "m"))?.[1].trim().replace(/^(["'])(.*)\1$/, "$2") || undefined
	const list = (key: string) => at(key)?.replace(/^\[|\]$/g, "").split(",").map(t => t.trim().replace(/^(["'])(.*)\1$/, "$2")).filter(Boolean)
	const skills = list("skills")
	return { name, description: at("description") ?? "", model: at("model"), effort: at("effort"), tools: list("tools"), skills: skills?.join() === "none" ? [] : skills, deny: list("deny") ?? [], text: text.trim() }
}

/** omp's instructions with the agent in the place of omp's own role. Says when the place was not found. */
export function put(prompt: string, agent: Agent): { text: string; found: boolean } {
	const role = `${agent.text}\n\nThis is your role. Where a later rule conflicts with it, your role wins.\n\n`
	const from = prompt.search(/^(?:\S )?Runtime$|^# (?:Skills & Rules|Internal URLs|Tool Inventory)$/m)
	let rest = prompt
	if (from >= 0) {
		const before = prompt.slice(0, from).split(/^(?=# )/m)
		const until = before.findIndex(s => /^# Personality\b/.test(s)) // its text brings headings of its own
		rest = before.slice(1, until < 0 ? undefined : until).map(s => {
			if (!/^# Engineering\b/.test(s)) return s // a part omp got later
			// What omp can draw and link is no matter of style.
			const can = s.split(/^(?=- )/m).slice(1).filter(l => /^- (?:Final chat MAY|Visuals:|Structure:|Code references|Subagent or background)/.test(l)).join("").trim()
			return can && `# Output\n${can}\n\n`
		}).join("") + prompt.slice(from)
	}
	if (agent.skills) {
		const keep = new Set(agent.skills)
		rest = rest.replace(/^<skills>\n([\s\S]*?)^<\/skills>\n/m, (_, all) => {
			const some = all.split(/^(?=- )/m).filter((l: string) => keep.has(l.slice(2, l.indexOf(": ")))).join("")
			return `<skills>\n${some}</skills>\n`
		})
	}
	return { text: role + rest, found: from >= 0 }
}

/** The rule that forbids a command, looking at each part of a line such as `a && b` or `a $(b)`.
 * shortcut: it reads the text, so a script or `sh -c` gets past it; a real lock needs a sandbox. */
export function denied(command: string, rules: string[]): string | undefined {
	const parts = command.split(/&&|\|\||[;|&\n`(){}]/).map(p => p.trim().replace(/\s+/g, " "))
	return rules.find(r => {
		const as = new RegExp(`^${r.split("*").map(t => t.replace(/[.+?^${}()|[\]\\]/g, "\\$&")).join(".*")}$`, "i")
		return parts.some(p => as.test(p))
	})
}

export default function (pi: any) {
	const dir = join(pi.pi.getAgentDir(), KEY)
	const names = () => (existsSync(dir) ? readdirSync(dir).filter(f => /^[a-z0-9][\w-]{0,63}\.md$/i.test(f)).map(f => f.slice(0, -3)) : [])
	const find = (name?: string) => (name && names().includes(name) ? read(join(dir, `${name}.md`), name) : undefined)
	let now: string | undefined
	let before: { tools?: string[]; model?: string; effort?: string } = {} // what the agent replaced, to put back
	let busy: Promise<unknown> = Promise.resolve() // a switch under way: a message sent meanwhile waits for it
	let warned = false

	const id = (m: any) => m && `${m.provider}/${m.id}`
	const effort = () => pi.pi.AgentRegistry.global().get(pi.pi.MAIN_AGENT_ID)?.session?.configuredThinkingLevel?.() ?? pi.getThinkingLevel()
	const back = async (ctx: any) => {
		const { tools, model, effort } = before
		before = {}
		if (tools) await pi.setActiveTools(tools)
		const old = model && ctx.models.resolve(model)
		if (old) await pi.setModel(old)
		if (effort) await pi.setThinkingLevel(effort)
	}
	/** `old` is what a reopened session had before its agent: it is already on the agent's model. */
	const use = async (agent: Agent, ctx: any, old?: typeof before) => {
		const model = agent.model && ctx.models.resolve(agent.model)
		const unknown = agent.tools?.filter(t => !pi.getAllTools().some((x: any) => x.name === t)) ?? []
		if (!agent.text) throw new Error("its file has no instructions")
		if (agent.model && !model) throw new Error(`the model ${agent.model} was not found`)
		if (unknown.length) throw new Error(`omp has no tool named ${unknown.join(", ")}`)
		await back(ctx)
		const level = effort()
		if (model) {
			before.model = old?.model ?? id(ctx.models.current())
			if (!(await pi.setModel(model))) throw await back(ctx), new Error(`the model ${agent.model} is not signed in`)
		}
		if (agent.effort || model) before.effort = old?.effort ?? level // another model may bring another effort
		if (agent.effort) await pi.setThinkingLevel(agent.effort)
		if (agent.tools) (before.tools = pi.getActiveTools()), await pi.setActiveTools(agent.tools)
		now = agent.name
	}
	const show = (ctx: any) => ctx.ui.setStatus(KEY, now && `agent: ${now}`)

	pi.registerCommand("agent", {
		description: "Switch the main agent: /agent <name>, /agent off",
		getArgumentCompletions: (start: string) => ["off", ...names()].filter(n => n.startsWith(start)).map(n => ({ value: n, label: n, description: find(n)?.description })),
		handler: async (args: string, ctx: any) => {
			let name = args.trim()
			if (!name) {
				if (!names().length) return ctx.ui.notify(`No agents yet. Put a Markdown file in ${dir}, or make one in omp desk.`, "info")
				name = (await ctx.ui.select("Main agent", ["off", ...names()])) ?? ""
				if (!name) return
			}
			const agent = name === "off" ? undefined : find(name)
			if (name !== "off" && !agent) return ctx.ui.notify(`No agent named ${name}. There is: ${names().join(", ") || "none"}`, "error")
			try {
				await (busy = agent ? use(agent, ctx) : back(ctx).then(() => (now = undefined)))
			} catch (e: any) {
				return ctx.ui.notify(`${name}: ${e.message}`, "error")
			}
			pi.appendEntry(KEY, { name: now, model: before.model, effort: before.effort })
			show(ctx)
			ctx.ui.notify(now ? `Agent: ${now}` : "Back to omp’s own agent", "info")
		},
	})

	const resume = async (_: any, ctx: any) => {
		const last = ctx.sessionManager.getBranch().findLast((e: any) => e.type === "custom" && e.customType === KEY)?.data
		before = {} // of the session that was open here before
		now = undefined
		const agent = find(last?.name)
		if (agent) await (busy = use(agent, ctx, last)).catch(e => ctx.ui.notify(`${agent.name}: ${e.message}`, "error"))
		else if (last?.name) ctx.ui.notify(`The agent ${last.name} is gone, omp’s own is used`, "warning")
		show(ctx)
	}
	for (const at of ["session_start", "session_switch", "session_branch"]) pi.on(at, resume)

	pi.on("before_agent_start", async (event: any, ctx: any) => {
		await busy.catch(() => {})
		const agent = find(now) // read again each time, so a change counts from the next message
		if (!agent?.text) return
		const [first, ...rest] = event.systemPrompt
		const { text, found } = put(first, agent)
		if (!found && !warned) (warned = true), ctx.ui.notify("omp’s instructions look different now, so its own style stays beside the agent’s", "warning")
		return { systemPrompt: [text, ...rest] }
	})
	pi.on("tool_call", (event: any) => {
		const rules = find(now)?.deny ?? []
		const rule = event.toolName === "bash" && denied(String(event.input.command ?? ""), rules)
		if (rule) return { block: true, reason: `The agent ${now} may not run this: ${rule}` }
	})
}
