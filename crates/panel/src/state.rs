use crate::{db::Database, node_client::NodeClient};

pub struct PanelState {
    pub db: Database,
    pub node_client: NodeClient,
    pub jwt_secret: String,
}
