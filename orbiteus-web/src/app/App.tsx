import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Navigate, Route, Routes } from "react-router";

import { AppShell } from "@/components/layout/AppShell";
import { AccessPage } from "@/features/admin/AccessPage";
import { AgentRunsPage } from "@/features/admin/AgentRunsPage";
import { EvalDetailPage, EvalFormPage, EvalsPage } from "@/features/admin/EvalsPage";
import { ConfirmsPage } from "@/features/agents/ConfirmsPage";
import { MyAgentFormPage, MyAgentsPage } from "@/features/agents/MyAgentsPage";
import { AiCredentialsPage } from "@/features/admin/AiCredentialsPage";
import { AttachmentsPage } from "@/features/admin/AttachmentsPage";
import { AuditPage } from "@/features/admin/AuditPage";
import { BrandingPage } from "@/features/admin/BrandingPage";
import { CompaniesPage, CompanyFormPage } from "@/features/admin/CompaniesPage";
import { ConnectorsPage } from "@/features/admin/ConnectorsPage";
import { MailPage } from "@/features/admin/MailPage";
import { ModelsPage } from "@/features/admin/ModelsPage";
import { ModulesPage } from "@/features/admin/ModulesPage";
import { ParametersPage } from "@/features/admin/ParametersPage";
import { PartnersPage } from "@/features/admin/PartnersPage";
import { RolesPage } from "@/features/admin/RolesPage";
import { RulesPage } from "@/features/admin/RulesPage";
import { SchedulesPage } from "@/features/admin/SchedulesPage";
import { SequencesPage } from "@/features/admin/SequencesPage";
import { SystemPage } from "@/features/admin/SystemPage";
import { TokensPage } from "@/features/admin/TokensPage";
import { UserFormPage, UsersPage } from "@/features/admin/UsersPage";
import { WebhookFormPage, WebhooksPage } from "@/features/admin/WebhooksPage";
import { AssistantPage } from "@/features/assistant/AssistantPage";
import { ConsentPage } from "@/features/auth/ConsentPage";
import { ForgotPasswordPage } from "@/features/auth/ForgotPasswordPage";
import { LoginPage } from "@/features/auth/LoginPage";
import { ResetPasswordPage } from "@/features/auth/ResetPasswordPage";
import { DashboardPage } from "@/features/dashboard/DashboardPage";
import { KnowledgePage } from "@/features/knowledge/KnowledgePage";
import { PortalPage, ShareLandingPage } from "@/features/portal/PortalPage";
import { LanguagesPage } from "@/features/settings/LanguagesPage";
import { SecurityPage } from "@/features/settings/SecurityPage";
import { WelcomePage } from "@/features/welcome/WelcomePage";
import { isAdmin, useMe } from "@/lib/auth";

function AdminOnly({ children }: { children: ReactNode }) {
  const me = useMe();
  if (me.isLoading) return null;
  if (!isAdmin(me.data)) return <Navigate to="/home" replace />;
  return children;
}

function PublicHome() {
  const me = useMe();
  const { t } = useTranslation();
  if (me.isLoading) {
    return <p className="p-8 text-sm text-zinc-500">{t("loading")}</p>;
  }
  if (me.data) {
    return <Navigate to="/home" replace />;
  }
  return <WelcomePage />;
}

export function App() {
  return (
    <Routes>
      <Route path="/login" element={<LoginPage />} />
      <Route path="/forgot-password" element={<ForgotPasswordPage />} />
      <Route path="/reset/:token" element={<ResetPasswordPage />} />
      <Route path="/s/:token" element={<ShareLandingPage />} />
      <Route path="/portal" element={<PortalPage />} />
      <Route path="/" element={<PublicHome />} />
      <Route path="/welcome" element={<Navigate to="/" replace />} />
      <Route path="/oauth/consent" element={<ConsentPage />} />
      <Route element={<AppShell />}>
        <Route path="/home" element={<DashboardPage />} />
        <Route path="/settings/security" element={<SecurityPage />} />
        <Route path="/settings/languages" element={<LanguagesPage />} />
        <Route path="/assistant" element={<AssistantPage />} />
        <Route path="/agents" element={<MyAgentsPage />} />
        <Route path="/agents/new" element={<MyAgentFormPage />} />
        <Route path="/agents/runs" element={<AgentRunsPage />} />
        <Route path="/agents/confirms" element={<ConfirmsPage />} />
        <Route path="/agents/:code" element={<MyAgentFormPage />} />
        <Route
          path="/admin/companies"
          element={
            <AdminOnly>
              <CompaniesPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/companies/new"
          element={
            <AdminOnly>
              <CompanyFormPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/companies/:id"
          element={
            <AdminOnly>
              <CompanyFormPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/users"
          element={
            <AdminOnly>
              <UsersPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/users/new"
          element={
            <AdminOnly>
              <UserFormPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/users/:id"
          element={
            <AdminOnly>
              <UserFormPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/modules"
          element={
            <AdminOnly>
              <ModulesPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/audit"
          element={
            <AdminOnly>
              <AuditPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/system"
          element={
            <AdminOnly>
              <SystemPage />
            </AdminOnly>
          }
        />
        <Route path="/admin/ai" element={<AiCredentialsPage />} />
        <Route path="/admin/agents" element={<Navigate to="/agents" replace />} />
        <Route path="/admin/agent-runs" element={<Navigate to="/agents/runs" replace />} />
        <Route
          path="/admin/evals"
          element={
            <AdminOnly>
              <EvalsPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/evals/new"
          element={
            <AdminOnly>
              <EvalFormPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/evals/:id"
          element={
            <AdminOnly>
              <EvalDetailPage />
            </AdminOnly>
          }
        />
        <Route path="/admin/roles" element={<RolesPage />} />
        <Route path="/admin/access" element={<AccessPage />} />
        <Route path="/admin/mail" element={<MailPage />} />
        <Route path="/admin/webhooks" element={<WebhooksPage />} />
        <Route path="/admin/webhooks/new" element={<WebhookFormPage />} />
        <Route path="/admin/webhooks/:id" element={<WebhookFormPage />} />
        <Route path="/admin/attachments" element={<AttachmentsPage />} />
        <Route path="/admin/objects" element={<ModelsPage />} />
        <Route path="/admin/rules" element={<RulesPage />} />
        <Route path="/admin/parameters" element={<ParametersPage />} />
        <Route path="/admin/tokens" element={<TokensPage />} />
        <Route
          path="/admin/connectors"
          element={
            <AdminOnly>
              <ConnectorsPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/sequences"
          element={
            <AdminOnly>
              <SequencesPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/schedules"
          element={
            <AdminOnly>
              <SchedulesPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/partners"
          element={
            <AdminOnly>
              <PartnersPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/branding"
          element={
            <AdminOnly>
              <BrandingPage />
            </AdminOnly>
          }
        />
        <Route path="/knowledge" element={<KnowledgePage />} />
      </Route>
      <Route path="*" element={<Navigate to="/" replace />} />
    </Routes>
  );
}
