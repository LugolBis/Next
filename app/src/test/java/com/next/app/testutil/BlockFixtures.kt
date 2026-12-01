package com.next.app.testutil

import com.next.app.core.model.ServiceCall
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult

/** Service de test scripté : exécute [action] avec le contexte (variables courantes) et renvoie sa sortie. */
class ScriptedService(
    override val id: String,
    override val parameters: List<ParamSpec> = listOf(ParamSpec("p", required = false)),
    private val action: suspend (ExecutionContext, ServiceParams) -> String? = { _, _ -> null },
) : NextService {
    override val displayName = id
    override val description = "service de test"
    override suspend fun execute(context: ExecutionContext, params: ServiceParams) =
        ServiceResult.Success(action(context, params))
}

fun step(
    service: String,
    out: String? = null,
    params: Map<String, String> = emptyMap(),
    slots: Map<String, List<ServiceCall>> = emptyMap(),
) = ServiceCall(serviceId = service, params = params, outputVariable = out, slots = slots)

/** Un bloc `loop` : `times`, `index`, `checkFirst`, `max` ; étapes de « Répéter » (body) et de « Arrêter quand » (stop). */
fun loopStep(
    times: String? = null,
    index: String? = null,
    checkFirst: Boolean = false,
    max: String? = null,
    body: List<ServiceCall> = emptyList(),
    stop: List<ServiceCall> = emptyList(),
    out: String? = null,
): ServiceCall {
    val params = mutableMapOf<String, String>()
    times?.let { params["times"] = it }
    index?.let { params["indexVariable"] = it }
    if (checkFirst) params["checkFirst"] = "true"
    max?.let { params["maxIterations"] = it }
    val slots = mutableMapOf<String, List<ServiceCall>>()
    if (body.isNotEmpty()) slots["body"] = body
    if (stop.isNotEmpty()) slots["stopWhen"] = stop
    return step("loop", out, params, slots)
}

fun conditionStep(expression: String, out: String? = null, failIfFalse: Boolean = false) =
    step("condition", out, mapOf("expression" to expression) + if (failIfFalse) mapOf("failIfFalse" to "true") else emptyMap())