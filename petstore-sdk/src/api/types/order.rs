pub use crate::prelude::*;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq, Hash)]
pub struct Order {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(default)]
    #[serde(with = "crate::core::number_serializers::int::option")]
    pub id: Option<i64>,
    #[serde(rename = "petId")]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(default)]
    #[serde(with = "crate::core::number_serializers::int::option")]
    pub pet_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(default)]
    #[serde(with = "crate::core::number_serializers::int::option")]
    pub quantity: Option<i64>,
    #[serde(rename = "shipDate")]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(default)]
    #[serde(with = "crate::core::flexible_datetime::offset::option")]
    pub ship_date: Option<DateTime<FixedOffset>>,
    /// Order Status
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<OrderStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub complete: Option<bool>,
}

impl Order {
    pub fn builder() -> OrderBuilder {
        <OrderBuilder as Default>::default()
    }
}

#[derive(Clone, PartialEq, Default, Debug)]
#[non_exhaustive]
pub struct OrderBuilder {
    id: Option<i64>,
    pet_id: Option<i64>,
    quantity: Option<i64>,
    ship_date: Option<DateTime<FixedOffset>>,
    status: Option<OrderStatus>,
    complete: Option<bool>,
}

impl OrderBuilder {
    pub fn id(mut self, value: i64) -> Self {
        self.id = Some(value);
        self
    }

    pub fn pet_id(mut self, value: i64) -> Self {
        self.pet_id = Some(value);
        self
    }

    pub fn quantity(mut self, value: i64) -> Self {
        self.quantity = Some(value);
        self
    }

    pub fn ship_date(mut self, value: DateTime<FixedOffset>) -> Self {
        self.ship_date = Some(value);
        self
    }

    pub fn status(mut self, value: OrderStatus) -> Self {
        self.status = Some(value);
        self
    }

    pub fn complete(mut self, value: bool) -> Self {
        self.complete = Some(value);
        self
    }

    /// Consumes the builder and constructs a [`Order`].
    pub fn build(self) -> Result<Order, BuildError> {
        Ok(Order {
            id: self.id,
            pet_id: self.pet_id,
            quantity: self.quantity,
            ship_date: self.ship_date,
            status: self.status,
            complete: self.complete,
        })
    }
}
