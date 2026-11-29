package io.fereader.mobile

/**
 * Android Jetpack Compose / SAF wrapper scaffold for Fe Reader (Track BT).
 * Delegates all intents, plans, and policy gates to `fe_reader_uniffi`.
 * Document mutations remain strictly plan-only here (`approvedForApply == false`).
 */
data class AndroidReaderUiState(
    val documentUri: String? = null,
    val displayName: String = "",
    val currentPage: Int = 0,
    val searchQuery: String = "",
    val lastPlanSummary: String? = null,
    val accessibilityStatus: String = "TalkBack ready",
)

enum class MobileWorkflowAction(val id: String) {
    OPEN("open"),
    SEARCH("search"),
    INSPECT("inspect"),
    VALIDATE("validate"),
    ACCESSIBILITY("accessibility"),
    ANNOTATE("annotate"),
    FORM_FILL("form_fill"),
    PAGE_ORG("page_org"),
    REDACT("redact"),
    CONVERT("convert"),
}

interface UniFfiBridge {
    fun planMobileWorkflowAction(
        source: String,
        documentId: String,
        action: String,
    ): MobilePlanResult
}

data class MobilePlanResult(
    val planId: String,
    val writeMode: String,
    val approvedForApply: Boolean,
)

class FeReaderAndroidShell(private val bridge: UniFfiBridge) {
    var state: AndroidReaderUiState = AndroidReaderUiState()
        private set

    fun openFromSafIntent(documentUri: String, displayName: String): MobilePlanResult {
        state = state.copy(documentUri = documentUri, displayName = displayName, currentPage = 0)
        return bridge.planMobileWorkflowAction("ui", documentUri, MobileWorkflowAction.OPEN.id)
    }

    fun triggerAction(action: MobileWorkflowAction): MobilePlanResult {
        val docId = state.documentUri ?: "unopened"
        val plan = bridge.planMobileWorkflowAction("ui", docId, action.id)
        require(!plan.approvedForApply) { "Mobile wrapper must remain plan-only" }
        state = state.copy(lastPlanSummary = "${action.id}:${plan.writeMode}")
        return plan
    }
}
