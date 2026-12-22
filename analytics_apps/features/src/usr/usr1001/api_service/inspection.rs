use crate::usr::usr1001::api_dto::{InspectionError, ViewerAuditRow, ViewerDetail};
use crate::usr::usr1001::sql_mapper::{ViewerInspectionDao, ViewerInspectionTransaction};

/// 核對管理讀取權限後取指定檢視者資料。
pub(crate) async fn viewer_detail<D: ViewerInspectionDao>(
    dao: &D,
    hash: &str,
    id: &str,
) -> Result<ViewerDetail, InspectionError> {
    let (tx, viewer) = dao.authorize(hash, id).await?;
    tx.finish().await?;
    Ok(viewer)
}

/// 取指定檢視者最近一百筆帳號操作，沿用同一快照的讀取核權。
pub(crate) async fn viewer_audit<D: ViewerInspectionDao>(
    dao: &D,
    hash: &str,
    id: &str,
) -> Result<(ViewerDetail, Vec<ViewerAuditRow>), InspectionError> {
    let (mut tx, viewer) = dao.authorize(hash, id).await?;
    let rows = tx.audit_rows(id).await?;
    tx.finish().await?;
    Ok((viewer, rows))
}

/// 在同一快照判定指定檢視者的兩個現行報表 Read 權限。
pub(crate) async fn report_access<D: ViewerInspectionDao>(
    dao: &D,
    hash: &str,
    id: &str,
) -> Result<(ViewerDetail, Vec<(&'static str, bool)>), InspectionError> {
    let (mut tx, viewer) = dao.authorize(hash, id).await?;
    let rows = tx.report_access(&viewer.id).await?;
    tx.finish().await?;
    Ok((viewer, rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct MockDao(Rc<RefCell<Vec<&'static str>>>);
    struct MockTx(Rc<RefCell<Vec<&'static str>>>);

    impl ViewerInspectionDao for MockDao {
        type Transaction<'a> = MockTx;

        async fn authorize<'a>(
            &'a self,
            token_hash: &str,
            viewer_id: &str,
        ) -> Result<(Self::Transaction<'a>, ViewerDetail), InspectionError> {
            assert_eq!((token_hash, viewer_id), ("session-hash", "viewer-1"));
            self.0.borrow_mut().push("authorize");
            Ok((
                MockTx(self.0.clone()),
                ViewerDetail {
                    id: viewer_id.into(),
                    account: "viewer".into(),
                    status: "active".into(),
                    joined: "2026-12-20".into(),
                },
            ))
        }
    }

    impl ViewerInspectionTransaction for MockTx {
        async fn audit_rows(
            &mut self,
            viewer_id: &str,
        ) -> Result<Vec<ViewerAuditRow>, InspectionError> {
            assert_eq!(viewer_id, "viewer-1");
            self.0.borrow_mut().push("audit");
            Ok(Vec::new())
        }

        async fn report_access(
            &mut self,
            viewer_id: &str,
        ) -> Result<Vec<(&'static str, bool)>, InspectionError> {
            assert_eq!(viewer_id, "viewer-1");
            self.0.borrow_mut().push("access");
            Ok(vec![("Chat", true)])
        }

        async fn finish(self) -> Result<(), InspectionError> {
            self.0.borrow_mut().push("finish");
            Ok(())
        }
    }

    #[tokio::test]
    async fn usr1001_unit_004_inspection_keeps_authorization_reads_and_finish_in_one_port() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let dao = MockDao(events.clone());
        let (_, audit) = viewer_audit(&dao, "session-hash", "viewer-1")
            .await
            .unwrap();
        assert!(audit.is_empty());
        assert_eq!(&*events.borrow(), &["authorize", "audit", "finish"]);
        events.borrow_mut().clear();
        let (_, access) = report_access(&dao, "session-hash", "viewer-1")
            .await
            .unwrap();
        assert_eq!(access, vec![("Chat", true)]);
        assert_eq!(&*events.borrow(), &["authorize", "access", "finish"]);
    }
}
